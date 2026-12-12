'use strict';

const $ = selector => document.querySelector(selector);
const signIn = $('#sign-in');
const loginForm = $('#login-form');
const loginSubmit = loginForm.querySelector('[type=submit]');
const loginError = $('#login-error');
const album = $('#album');
const lists = $('#lists');
const listButtons = lists.querySelectorAll('[data-list]');
const entriesHeading = $('#entries-heading');
const wishFilters = $('#wish-filters');
const filterButtons = wishFilters.querySelectorAll('[data-category-filter]');
const cards = $('#cards');
const profilePanelElement = $('.profile-panel');
const listStatus = $('#list-status');
const retry = $('#retry');
const add = $('#add');
const editor = $('#editor');
const form = $('#wish-form');
const submit = form.querySelector('[type=submit]');
const cancel = $('#cancel-edit');
const formError = $('#form-error');

const listEndpoints = {own: '/wishes', partner: '/partner/wishes'};
const emptyMessages = {
  own: {
    all: 'Пока нет желаний. Добавь первое!',
    gift: 'В твоём списке пока нет подарков.',
    together: 'В твоём списке пока нет записей «Вместе».',
  },
  partner: {
    all: 'В списке партнёра пока нет желаний.',
    gift: 'В списке партнёра пока нет подарков.',
    together: 'В списке партнёра пока нет записей «Вместе».',
  },
};
let activeList = 'own';
const categoryByList = {own: 'all', partner: 'all'};
let listRequest;
let wishes = [];
let saving = false;
let editingId = null;
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
const cardMotion = new WeakMap();
const cardResize = new ResizeObserver(layoutCards);
let showingAlbum = false;

reduceMotion.addEventListener('change', () => {
  if (reduceMotion.matches) {
    for (const element of [profilePanelElement, listStatus, ...cards.children]) {
      for (const animation of element.getAnimations()) animation.cancel();
    }
  }
});

function setLoading(loading) {
  album.setAttribute('aria-busy', String(loading));
  album.classList.toggle('album-pending', loading && showingAlbum);
  profilePanelElement.inert = cards.inert = loading;
}

function reveal(element) {
  if (!reduceMotion.matches && !element.hidden) {
    element.animate([{opacity: .45, translate: '0 4px'}, {opacity: 1, translate: '0 0'}], {
      duration: 210, easing: 'cubic-bezier(.2,.7,.25,1)',
    });
  }
}

function clearCards() {
  cardResize.disconnect();
  cards.removeAttribute('data-packed');
  cards.replaceChildren();
}

function layoutCards() {
  const styles = getComputedStyle(cards);
  const columns = Number(styles.getPropertyValue('--wish-columns'));
  if (!(columns > 1) || !cards.firstElementChild) return;

  const gap = parseFloat(styles.rowGap);
  const offsets = Array(columns).fill(0);
  const elements = [...cards.children];
  const heights = elements.map(card => card.getBoundingClientRect().height);
  // Place cards in source order so the visual scan and keyboard order agree.
  for (const [index, card] of elements.entries()) {
    const top = Math.min(...offsets);
    const lane = offsets.indexOf(top);
    card.style.setProperty('--wish-column', lane + 1);
    card.style.setProperty('--wish-offset', `${top}px`);
    offsets[lane] += heights[index] + gap;
  }
  cards.setAttribute('data-packed', '');
}

function cardPositions() {
  return reduceMotion.matches ? null : new Map([...cards.children].map(card => [card.dataset.wishId, card.getBoundingClientRect()]));
}

function animateCards(previous, revealNew = false) {
  if (!previous || reduceMotion.matches) return;
  const elements = [...cards.children];
  for (const card of elements) cardMotion.get(card)?.cancel();
  const positions = elements.map(card => card.getBoundingClientRect());
  for (const [index, card] of elements.entries()) {
    const before = previous.get(card.dataset.wishId);
    if (!before) {
      if (revealNew) reveal(card);
      continue;
    }
    const after = positions[index];
    const x = before.left - after.left, y = before.top - after.top;
    if (Math.abs(x) < 1 && Math.abs(y) < 1) continue;
    cardMotion.set(card, card.animate([{transform: `translate(${x}px, ${y}px)`}, {transform: 'none'}], {
      duration: 240, easing: 'cubic-bezier(.2,.7,.25,1)',
    }));
  }
}

function showSignIn(message = '') {
  listRequest?.abort();
  delete document.body.dataset.theme;
  delete document.body.dataset.scene;
  showingAlbum = false;
  setLoading(false);
  visibleProfile = null;
  profileForm.reset();
  form.reset();
  draftPortrait = null;
  draftBanner = '';
  showPortraitDraft();
  $('#profile-photo').removeAttribute('src');
  $('#profile-banner').style.removeProperty('--banner-art');
  $('#banner-preview').style.removeProperty('--banner-art');
  $('#profile-name').textContent = '';
  $('#profile-note').textContent = '';
  if (editor.open) editor.close();
  if (profileEditor.open) profileEditor.close();
  wishes = [];
  categoryByList.own = categoryByList.partner = 'all';
  clearCards();

  $('#status').textContent = '';
  lists.hidden = entriesHeading.hidden = wishFilters.hidden = album.hidden = true;
  loginError.textContent = message;
  signIn.hidden = false;
  loginForm.elements.login.focus();
}

function render() {
  renderProfile(activeList);
  renderWishes();
}

function renderWishes() {
  const category = categoryByList[activeList];
  const shownWishes = category === 'all' ? wishes : wishes.filter(wish => wish.category === category);
  for (const button of filterButtons) {
    button.setAttribute('aria-pressed', String(button.dataset.categoryFilter === category));
  }
  clearCards();
  for (const wish of shownWishes) {
    const card = $('#card-template').content.cloneNode(true);
    card.querySelector('.card').dataset.wishId = wish.id;
    const kind = card.querySelector('.wish-kind');
    kind.dataset.kind = wish.category;
    kind.textContent = wish.category === 'together' ? 'Вместе' : 'Подарок';
    card.querySelector('h3').textContent = wish.name;
    const note = card.querySelector('.note');
    note.hidden = !wish.note;
    if (wish.note) note.textContent = `«${wish.note}»`;
    renderWishDetails(card, wish, activeList);
    if (activeList === 'own') {
      card.querySelector('.wish-actions').hidden = false;
      card.querySelector('.wish-edit').addEventListener('click', () => openWish(wish));
      card.querySelector('.wish-delete').addEventListener('click', () => deleteWish(wish));
    }
    cards.append(card);
  }

  listStatus.textContent = emptyMessages[activeList][category];
  listStatus.hidden = shownWishes.length > 0;
  layoutCards();
  for (const card of cards.children) cardResize.observe(card, {box: 'border-box'});
}

async function loadWishes({afterLogin = false} = {}) {
  // A slow response from an old tab must not replace the current list.
  listRequest?.abort();
  listRequest = new AbortController();
  const {signal} = listRequest;
  const endpoint = listEndpoints[activeList];
  const isOwn = activeList === 'own';
  let partnerAmbiguous = false;
  // Keep the last complete page in place until the next profile and list arrive together.
  setLoading(true);
  wishFilters.hidden = true;
  for (const button of listButtons) {
    button.setAttribute('aria-pressed', String(button.dataset.list === activeList));
  }
  add.disabled = true;
  retry.hidden = true;
  if (!showingAlbum) {
    profilePanelElement.hidden = true;
    listStatus.hidden = false;
    listStatus.textContent = 'Загружаем альбом…';
  }
  try {
    const [response, profileResponse] = await Promise.all([
      fetch(endpoint, {signal}), fetch(profileEndpoints[activeList], {signal}),
    ]);
    if (signal.aborted) return;
    if (response.status === 401 || profileResponse.status === 401) {
      showSignIn(afterLogin ? 'Не удалось сохранить сессию. Проверь, что браузер принимает cookie.' : '');
      return;
    }
    partnerAmbiguous = !isOwn && (response.status === 409 || profileResponse.status === 409);
    if (!response.ok) throw new Error(`GET ${endpoint}: ${response.status}`);
    const missingPartner = !isOwn && profileResponse.status === 404;
    if (!profileResponse.ok && !missingPartner) throw new Error(`Profile request: ${profileResponse.status}`);
    const [items, profile] = await Promise.all([response.json(), missingPartner ? null : profileResponse.json()]);
    if (signal.aborted) return;
    if (!Array.isArray(items)) throw new Error('Expected a list of wishes');
    const upperPrice = form.elements.price_max;
    upperPrice.disabled = !isOwn || response.headers.get('x-wish-price-range') !== '1';
    upperPrice.closest('label').hidden = upperPrice.disabled;
    visibleProfile = profile;
    $('#page-title').textContent = isOwn ? 'Мои желания' : 'Желания партнёра';
    wishes = items.reverse(); // The API returns oldest first; show newest first.
    render();
    profilePanelElement.hidden = false;
    signIn.hidden = true;
    album.hidden = false;
    lists.hidden = entriesHeading.hidden = wishFilters.hidden = false;
    add.hidden = add.disabled = !isOwn;
    showingAlbum = true;
    reveal(profilePanelElement);
    reveal(listStatus);
    animateCards(new Map(), true);
  } catch {
    if (signal.aborted) return;
    showingAlbum = false;
    visibleProfile = null;
    wishes = [];
    clearCards();
    profilePanelElement.hidden = true;
    listStatus.hidden = false;
    listStatus.textContent = partnerAmbiguous
      ? 'В этой базе больше двух аккаунтов. Попроси администратора оставить одну пару. Свой альбом по-прежнему доступен.'
      : 'Не удалось загрузить альбом.';
    retry.hidden = false;
  } finally {
    if (!signal.aborted) setLoading(false);
  }
}

loginForm.addEventListener('submit', async event => {
  event.preventDefault();
  if (loginSubmit.disabled) return;
  const {login, password} = loginForm.elements;
  loginError.textContent = '';
  loginSubmit.disabled = true;
  try {
    const response = await fetch('/login', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({login: login.value.trim(), password: password.value}),
    });
    if (response.status === 401) {
      loginError.textContent = 'Неверный логин или пароль.';
      password.select();
      return;
    }
    if (response.status === 429) {
      loginError.textContent = 'Слишком много попыток. Попробуй через минуту.';
      return;
    }
    if (response.status !== 204) throw new Error(`POST /login: ${response.status}`);
    password.value = '';
    activeList = 'own';
    signIn.hidden = true;
    album.hidden = false;
    await loadWishes({afterLogin: true});
    if (signIn.hidden) $('#page-title').focus();
  } catch {
    loginError.textContent = 'Не удалось войти. Попробуй ещё раз.';
  } finally {
    loginSubmit.disabled = false;
  }
});

for (const button of listButtons) {
  button.addEventListener('click', () => {
    if (button.dataset.list === activeList) return;
    activeList = button.dataset.list;
    loadWishes();
  });
}

for (const button of filterButtons) {
  button.addEventListener('click', () => {
    const category = button.dataset.categoryFilter;
    if (wishFilters.hidden || category === categoryByList[activeList]) return;
    const previous = cardPositions();
    categoryByList[activeList] = category;
    renderWishes();
    animateCards(previous, true);
  });
}

function updateNotePlaceholder() {
  form.elements.note.placeholder = form.elements.category.value === 'together'
    ? 'Например: возьмём термос и пойдём к реке'
    : 'Например: нравится именно этот цвет';
}

form.elements.category.addEventListener('change', updateNotePlaceholder);
function updateRating() {
  const {rated, hearts} = form.elements;
  hearts.disabled = !rated.checked;
  const value = Number(hearts.value) / 2;
  hearts.setAttribute('aria-valuetext', `${String(value).replace('.', ',')} из 5`);
  renderHearts($('#heart-preview'), rated.checked ? value : null);
}
function openWish(wish) {
  if (saving || activeList !== 'own') return;
  form.reset();
  editingId = wish?.id ?? null;
  $('#editor-title').textContent = wish ? 'Изменить желание' : 'Новое желание';
  if (wish) {
    const fields = form.elements;
    fields.name.value = wish.name;
    fields.category.value = wish.category;
    fields.note.value = wish.note ?? '';
    fields.url.value = wish.url ?? '';
    for (const [field, amount] of [[fields.price, wish.price_kopecks], [fields.price_max, wish.price_max_kopecks]]) {
      if (amount != null) field.value = (amount / 100).toFixed(2).replace('.', ',');
    }
    fields.rated.checked = wish.wish_strength != null;
    if (fields.rated.checked) fields.hearts.value = wish.wish_strength;
  }
  formError.textContent = '';
  updateNotePlaceholder();
  updateRating();
  editor.showModal();
}
add.addEventListener('click', () => openWish());
form.elements.rated.addEventListener('change', updateRating);
form.elements.hearts.addEventListener('input', updateRating);
cancel.addEventListener('click', () => editor.close());
editor.addEventListener('cancel', event => { if (saving) event.preventDefault(); });
retry.addEventListener('click', () => loadWishes());

function parsePrice(value) {
  const raw = value.trim();
  if (!raw) return null;
  const parts = /^(\d+)(?:[,.](\d{1,2}))?$/.exec(raw);
  if (!parts) return NaN;
  const amount = Number(parts[1]) * 100 + Number((parts[2] ?? '').padEnd(2, '0'));
  return Number.isSafeInteger(amount) ? amount : NaN;
}

form.addEventListener('submit', async event => {
  event.preventDefault();
  if (saving) return;
  const data = new FormData(form);
  const name = data.get('name').trim();
  if (!name) {
    formError.textContent = 'Напиши название желания.';
    form.elements.name.focus();
    return;
  }
  const rawUrl = data.get('url').trim();
  const url = rawUrl ? httpUrl(rawUrl) : null;
  if (rawUrl && !url) {
    formError.textContent = 'Укажи ссылку, которая начинается с http:// или https://.';
    return;
  }
  const price = parsePrice(data.get('price'));
  const priceMax = parsePrice(data.get('price_max') ?? '');
  if (Number.isNaN(price) || Number.isNaN(priceMax)) {
    formError.textContent = 'Укажи цену в рублях, например 1499,90.';
    return;
  }
  if (priceMax !== null && (price === null || priceMax < price)) {
    formError.textContent = 'Укажи обе границы: цена «до» не может быть меньше цены «от».';
    return;
  }

  saving = true;
  submit.disabled = true;
  cancel.disabled = true;
  formError.textContent = '';
  try {
    const id = editingId;
    const response = await fetch(id === null ? '/wishes' : `/wishes/${id}`, {
      method: id === null ? 'POST' : 'PUT',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({name, category: data.get('category'), note: data.get('note').trim() || null, url, price_kopecks: price, price_max_kopecks: priceMax, wish_strength: data.has('rated') ? Number(data.get('hearts')) : null}),
    });
    if (response.status === 401) {
      showSignIn('Сессия закончилась. Войди снова, чтобы добавить желание.');
      return;
    }
    if (response.status !== (id === null ? 201 : 200)) {
      formError.textContent = response.status === 422
        ? 'Сервер отклонил данные. Проверь поля желания.'
        : 'Не удалось сохранить желание. Попробуй ещё раз.';
      return;
    }
    const saved = await response.json();
    const previous = cardPositions();
    if (id === null) wishes.unshift(saved);
    else wishes = wishes.map(wish => wish.id === id ? saved : wish);
    render();
    animateCards(previous, true);
    editor.close();
    $('#status').textContent = 'Желание сохранено.';
  } catch {
    formError.textContent = 'Сервер не подтвердил сохранение. Проверь список перед повторной отправкой.';
  } finally {
    saving = false;
    submit.disabled = false;
    cancel.disabled = false;
  }
});

async function deleteWish(wish) {
  if (saving || activeList !== 'own' || !window.confirm(`Удалить «${wish.name}»?`)) return;
  saving = true;
  try {
    const response = await fetch(`/wishes/${wish.id}`, {method: 'DELETE'});
    if (response.status === 401) return showSignIn('Сессия закончилась. Войди снова.');
    if (response.status !== 204) throw new Error(`DELETE: ${response.status}`);
    if (activeList === 'own' && !cards.inert && showingAlbum) {
      const previous = cardPositions();
      wishes = wishes.filter(item => item.id !== wish.id);
      render();
      animateCards(previous);
    } else if (activeList === 'own') {
      // Re-read if a concurrent tab switch started its GET before the deletion committed.
      await loadWishes();
    }
    $('#status').textContent = 'Желание удалено.';
  } catch {
    $('#status').textContent = 'Не удалось удалить желание. Обнови список и попробуй снова.';
  } finally { saving = false; }
}

$('#logout').addEventListener('click', async event => {
  const button = event.currentTarget;
  if (saving || savingProfile || button.disabled) return;
  button.disabled = true;
  try {
    const response = await fetch('/logout', {method: 'POST'});
    if (response.status !== 204) throw new Error(`Logout: ${response.status}`);
    showSignIn();
  } catch {
    $('#status').textContent = 'Не удалось выйти. Попробуй ещё раз.';
  } finally { button.disabled = false; }
});

loadWishes();
