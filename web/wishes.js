'use strict';

const $ = selector => document.querySelector(selector);
const signIn = $('#sign-in');
const loginForm = $('#login-form');
const loginSubmit = loginForm.querySelector('[type=submit]');
const loginError = $('#login-error');
const album = $('#album');
const lists = $('#lists');
const listButtons = lists.querySelectorAll('[data-list]');
const layouts = $('#layouts');
const cards = $('#cards');
const listStatus = $('#list-status');
const retry = $('#retry');
const add = $('#add');
const editor = $('#editor');
const form = $('#wish-form');
const submit = form.querySelector('[type=submit]');
const cancel = $('#cancel-edit');
const formError = $('#form-error');
const plural = new Intl.PluralRules('ru');
const wishWords = {one: 'желание', few: 'желания', many: 'желаний', other: 'желания'};
const listEndpoints = {own: '/wishes', partner: '/partner/wishes'};
let activeList = 'own';
let listRequest;
let wishes = [];
let saving = false;

function showSignIn(message = '') {
  if (editor.open) editor.close();
  if (profileEditor.open) profileEditor.close();
  wishes = [];
  cards.replaceChildren();
  $('#count').textContent = '';
  $('#status').textContent = '';
  lists.hidden = layouts.hidden = album.hidden = true;
  loginError.textContent = message;
  signIn.hidden = false;
  loginForm.elements.login.focus();
}

function render() {
  renderProfile(activeList);
  cards.replaceChildren();
  for (const wish of wishes) {
    const card = $('#card-template').content.cloneNode(true);
    const kind = card.querySelector('.wish-kind');
    kind.dataset.kind = wish.category;
    kind.textContent = wish.category === 'together' ? 'Вместе' : 'Подарок';
    card.querySelector('h3').textContent = wish.name;
    const note = card.querySelector('.note');
    note.hidden = !wish.note;
    if (wish.note) note.textContent = `«${wish.note}»`;
    renderWishDetails(card, wish, activeList);
    cards.append(card);
  }
  $('#count').textContent = `${wishes.length} ${wishWords[plural.select(wishes.length)]}`;
  listStatus.textContent = activeList === 'own'
    ? 'Пока нет желаний. Добавь первое!'
    : 'В списке партнёра пока нет желаний.';
  listStatus.hidden = wishes.length > 0;
}

async function loadWishes({afterLogin = false} = {}) {
  // A slow response from an old tab must not replace the current list.
  listRequest?.abort();
  listRequest = new AbortController();
  const {signal} = listRequest;
  const endpoint = listEndpoints[activeList];
  const isOwn = activeList === 'own';
  for (const button of listButtons) {
    button.setAttribute('aria-pressed', String(button.dataset.list === activeList));
  }
  $('#page-title').textContent = isOwn ? 'Мои желания' : 'Желания партнёра';
  $('#count').textContent = '';
  cards.replaceChildren();
  add.hidden = !isOwn || lists.hidden;
  add.disabled = true;
  retry.hidden = true;
  listStatus.hidden = false;
  listStatus.textContent = 'Загружаем желания…';
  try {
    const response = await fetch(endpoint, {signal});
    if (signal.aborted) return;
    if (response.status === 401) {
      showSignIn(afterLogin ? 'Не удалось сохранить сессию. Проверь, что браузер принимает cookie.' : '');
      return;
    }
    if (!response.ok) throw new Error(`GET ${endpoint}: ${response.status}`);
    const items = await response.json();
    if (signal.aborted) return;
    if (!Array.isArray(items)) throw new Error('Expected a list of wishes');
    wishes = items.reverse(); // The API returns oldest first; show newest first.
    render();
    lists.hidden = layouts.hidden = false;
    add.hidden = add.disabled = !isOwn;
  } catch {
    if (signal.aborted) return;
    listStatus.textContent = 'Не удалось загрузить желания.';
    retry.hidden = false;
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

function updateNotePlaceholder() {
  form.elements.note.placeholder = form.elements.category.value === 'together'
    ? 'Например: возьмём термос и пойдём к реке'
    : 'Например: нравится именно этот цвет';
}

form.elements.category.addEventListener('change', updateNotePlaceholder);
add.addEventListener('click', () => {
  form.reset();
  formError.textContent = '';
  updateNotePlaceholder();
  editor.showModal();
});
cancel.addEventListener('click', () => editor.close());
editor.addEventListener('cancel', event => { if (saving) event.preventDefault(); });
retry.addEventListener('click', () => loadWishes());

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

  saving = true;
  submit.disabled = true;
  cancel.disabled = true;
  formError.textContent = '';
  try {
    const response = await fetch('/wishes', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({name, category: data.get('category'), note: data.get('note').trim() || null}),
    });
    if (response.status === 401) {
      showSignIn('Сессия закончилась. Войди снова, чтобы добавить желание.');
      return;
    }
    if (response.status !== 201) {
      formError.textContent = response.status === 422
        ? 'Сервер отклонил данные. Проверь название и категорию.'
        : 'Не удалось сохранить желание. Попробуй ещё раз.';
      return;
    }
    const saved = await response.json();
    wishes.unshift(saved);
    render();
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

for (const button of document.querySelectorAll('[data-variant]')) {
  button.addEventListener('click', () => {
    cards.dataset.layout = button.dataset.variant;
    for (const option of document.querySelectorAll('[data-variant]')) {
      option.setAttribute('aria-pressed', String(option === button));
    }
  });
}

loadWishes();
