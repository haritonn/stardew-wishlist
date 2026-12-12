'use strict';

// Defaults carry no user data. Published choices come from the profile response.
const previewProfiles = {
  own: {photo: 'local-reference-assets/demo-Elliott.png', appearance: {scene: 'coast', tone: 'honey', banner: 'waves', items: ['', '', '']}},
  partner: {photo: 'local-reference-assets/demo-Leah.png', appearance: {scene: 'coast', tone: 'honey', banner: 'waves', items: ['', '', '']}},
};
const profileEndpoints = {own: '/profile', partner: '/partner/profile'};
let visibleProfile = null;
const referenceArt = new Image();
referenceArt.onerror = () => document.documentElement.classList.add('no-local-art');
referenceArt.src = 'local-reference-assets/portrait-dialog-frame.png';
const profileUpload = document.querySelector('#profile-upload');
const albumThemes = new Map([['honey', 'honey'], ['rose', 'rose'], ['fern', 'mint'], ['mist', 'lilac']]);
const profileEditor = document.querySelector('#profile-editor');
const profileForm = document.querySelector('#profile-form');
const profileSaveError = document.querySelector('#profile-save-error');
let savingProfile = false;
const profilePanel = document.querySelector('.profile-panel');
const profileNote = document.querySelector('#profile-note');

const items = new Map([
  ['junimo', ['Джунимо', 'stardew-junimo']], ['rose', ['Волшебная роза', 'stardew-fairy-rose']],
  ['daffodil', ['Нарцисс', 'stardew-daffodil']], ['stardrop', ['Чудофрукт', 'shelf-stardrop']],
  ['strawberry', ['Клубника', 'shelf-strawberry']], ['sunflower', ['Подсолнух', 'shelf-sunflower']],
  ['grapes', ['Виноград', 'shelf-grapes']], ['diamond', ['Алмаз', 'shelf-diamond']],
  ['ruby', ['Рубин', 'shelf-ruby']], ['shell', ['Радужная ракушка', 'shelf-shell']],
  ['coral', ['Коралл', 'shelf-coral']], ['nautilus', ['Наутилус', 'shelf-nautilus']],
  ['amethyst', ['Аметист', 'shelf-amethyst']], ['emerald', ['Изумруд', 'shelf-emerald']],
  ['prismatic', ['Радужный осколок', 'shelf-prismatic']], ['pearl', ['Жемчужина', 'shelf-pearl']],
  ['coffee', ['Кофе', 'shelf-coffee']], ['cake', ['Розовый торт', 'shelf-cake']],
  ['honey', ['Мёд', 'shelf-honey']], ['icecream', ['Мороженое', 'shelf-icecream']],
  ['bluejazz', ['Голубой джаз', 'shelf-bluejazz']], ['tulip', ['Тюльпан', 'shelf-tulip']],
  ['poppy', ['Мак', 'shelf-poppy']],
]);
const {banner: bannerSelect, skill: skillSelect} = profileForm.elements;
const bannerUpload = document.querySelector('#banner-upload');
const bannerStatus = document.querySelector('#banner-status');
const customBannerOption = bannerSelect.querySelector('[value="custom"]');
let draftBanner = '';
let draftPortrait = null;
let bannerRequest = 0;
let portraitRequest = 0;
const spriteSelects = Array.from({length: 3}, (_, index) => {
  const label = document.createElement('label');
  label.className = 'sprite-control';
  const select = document.createElement('select');
  select.setAttribute('aria-label', `Ячейка ${index + 1}`);
  select.add(new Option('Пусто', ''));
  for (const [id, [name]] of items) select.add(new Option(name, id));
  const icon = document.createElement('span');
  icon.className = 'inventory-cell';
  icon.setAttribute('aria-hidden', 'true');
  label.append(icon, select);
  document.querySelector('#sprite-controls').append(label);
  return select;
});

function renderItem(cell, id) {
  cell.replaceChildren();
  const item = items.get(id);
  if (!item) return;
  const [, asset] = item;
  const sprite = new Image(24, 24);
  sprite.onerror = () => { sprite.onerror = null; sprite.src = 'assets/sprig.png'; };
  sprite.src = `local-reference-assets/${asset}.png`;
  sprite.alt = '';
  cell.append(sprite);
}

function renderBanner(element, banner, customBanner) {
  element.dataset.banner = banner;
  element.hidden = banner === 'off';
  if (banner === 'custom' && customBanner) element.style.setProperty('--banner-art', `url("${customBanner}")`);
  else element.style.removeProperty('--banner-art');
}

function renderAppearance({scene, tone, banner, custom_banner, items: shelfItems}, editable) {
  document.body.dataset.theme = albumThemes.get(tone) ?? 'honey';
  document.body.dataset.scene = scene;
  profilePanel.dataset.palette = tone;
  profileNote.textContent = visibleProfile?.note ?? '';
  profileNote.hidden = !profileNote.textContent;
  const bannerElement = document.querySelector('#profile-banner');
  renderBanner(bannerElement, banner, custom_banner);
  bannerElement.setAttribute('aria-label', bannerSelect.querySelector(`option[value="${banner}"]`).textContent);
  const skillElement = document.querySelector('#profile-skill');
  const skill = visibleProfile?.favorite_skill;
  skillElement.hidden = !skill;
  if (skill) {
    const icon = skillElement.querySelector('img');
    icon.onerror = () => { icon.onerror = null; icon.src = 'assets/sprig.png'; };
    icon.src = `local-reference-assets/skill-${skill}.png`;
    skillElement.querySelector('strong').textContent = [...skillSelect.options].find(option => option.value === skill).textContent;
  }
  document.querySelector('#profile-shelf').replaceChildren(...shelfItems.map((id, i) => {
    const cell = document.createElement(editable ? 'button' : 'span');
    cell.className = 'inventory-cell';
    if (editable) cell.type = 'button';
    else cell.setAttribute('role', 'img');
    const label = `Ячейка ${i + 1}: ${items.get(id)?.[0] ?? 'пусто'}`;
    cell.setAttribute('aria-label', label);
    cell.title = label;
    if (editable) cell.addEventListener('click', () => openProfileEditor(i));
    renderItem(cell, id);
    return cell;
  }));
}

function updateAppearancePreview() {
  profileEditor.querySelector('.scene-preview').dataset.scene = profileForm.elements.scene.value;
  profileEditor.querySelector('.palette-preview').dataset.palette = profileForm.elements.tone.value;
  renderBanner(document.querySelector('#banner-preview'), bannerSelect.value, draftBanner);
  for (const select of spriteSelects) renderItem(select.previousElementSibling, select.value);
}

function openProfileEditor(slot) {
  if (activeList !== 'own' || !visibleProfile || savingProfile) return;
  profileSaveError.textContent = '';
  bannerRequest += 1;
  portraitRequest += 1;
  const ownAppearance = visibleProfile.appearance ?? previewProfiles.own.appearance;
  profileForm.elements.scene.value = ownAppearance.scene;
  profileForm.elements.tone.value = ownAppearance.tone;
  profileForm.elements.display_name.value = visibleProfile.display_name;
  profileForm.elements.message.value = visibleProfile.note ?? '';
  draftBanner = ownAppearance.custom_banner ?? '';
  draftPortrait = ownAppearance.portrait ?? null;
  document.querySelector('#portrait-status').textContent = '';
  showPortraitDraft();
  customBannerOption.disabled = !draftBanner;
  bannerStatus.textContent = '';
  bannerSelect.value = ownAppearance.banner;
  skillSelect.value = visibleProfile.favorite_skill ?? '';
  spriteSelects.forEach((select, i) => { select.value = ownAppearance.items[i]; });
  updateAppearancePreview();
  profileEditor.showModal();
  if (slot !== undefined) spriteSelects[slot].focus();
}
document.querySelector('#edit-profile').addEventListener('click', () => openProfileEditor());
document.querySelector('#choose-banner').addEventListener('click', () => bannerUpload.click());

async function cropJpeg(file, w, h) {
  if (file.size > 12_000_000) throw new Error('Image exceeds the input limit');
  const bitmap = await createImageBitmap(file);
  try {
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const scale = Math.max(w / bitmap.width, h / bitmap.height);
    const width = bitmap.width * scale, height = bitmap.height * scale;
    const context = canvas.getContext('2d');
    context.fillStyle = '#352a32';
    context.fillRect(0, 0, w, h);
    context.drawImage(bitmap, (w - width) / 2, (h - height) / 2, width, height);
    return canvas.toDataURL('image/jpeg', .88);
  } finally { bitmap.close(); }
}

bannerUpload.addEventListener('change', async () => {
  const file = bannerUpload.files[0];
  if (!file) return;
  bannerUpload.value = '';
  const request = ++bannerRequest;
  try {
    const cropped = await cropJpeg(file, 480, 150);
    if (request !== bannerRequest || !profileEditor.open || savingProfile) return;
    draftBanner = cropped;
    customBannerOption.disabled = false;
    bannerSelect.value = 'custom';
    bannerStatus.textContent = '';
    updateAppearancePreview();
  } catch {
    if (request === bannerRequest && profileEditor.open) bannerStatus.textContent = 'Не удалось открыть файл. Выбери изображение до 12 МБ.';
  }
});
profileForm.addEventListener('input', updateAppearancePreview);
document.querySelector('#cancel-profile').addEventListener('click', () => profileEditor.close());
profileEditor.addEventListener('cancel', event => { if (savingProfile) event.preventDefault(); });
profileForm.addEventListener('submit', async event => {
  event.preventDefault();
  if (activeList !== 'own' || !visibleProfile || savingProfile) return;
  const appearance = {
    scene: profileForm.elements.scene.value,
    tone: profileForm.elements.tone.value,
    banner: bannerSelect.value, items: spriteSelects.map(select => select.value),
    custom_banner: bannerSelect.value === 'custom' ? draftBanner : null,
    portrait: draftPortrait,
  };
  const {display_name, message} = profileForm.elements;
  const submit = profileForm.querySelector('[type=submit]');
  const cancel = document.querySelector('#cancel-profile');
  savingProfile = submit.disabled = cancel.disabled = true;
  profileSaveError.textContent = '';
  try {
    const response = await fetch('/profile', {
      method: 'PUT', headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({display_name: display_name.value.trim(), note: message.value.trim() || null, favorite_skill: skillSelect.value || null, appearance}),
    });
    if (response.status === 401) {
      showSignIn('Сессия закончилась. Войди снова, чтобы сохранить профиль.');
      return;
    }
    if (response.status === 422) {
      profileSaveError.textContent = 'Проверь имя, заметку и оформление.';
      return;
    }
    if (!response.ok) throw new Error(`PUT /profile: ${response.status}`);
    visibleProfile = await response.json();

    profileEditor.close();
    render();
    document.querySelector('#edit-profile').focus({preventScroll: true});
  } catch {
    profileSaveError.textContent = 'Сервер не подтвердил сохранение. Попробуй ещё раз.';
  } finally {
    savingProfile = submit.disabled = cancel.disabled = false;
  }
});

const previewPrice = new Intl.NumberFormat('ru-RU', {style: 'currency', currency: 'RUB'});
const previewRangeStart = new Intl.NumberFormat('ru-RU', {minimumFractionDigits: 2, maximumFractionDigits: 2});
const heartShape = 'M1 3h2V1h4v2h2V1h4v2h2v6h-2v2h-2v2H9v2H7v-2H5v-2H3V9H1z';
const heartInset = 'M3 4h2V3h1v2h4V3h1v1h2v4h-2v2H9v2H7v-2H5V8H3z';

function renderHearts(container, value) {
  container.replaceChildren();
  container.hidden = value == null;
  if (container.hidden) return;
  container.setAttribute('aria-label', `Сила желания: ${String(value).replace('.', ',')} из 5`);
  for (let i = 0; i < 5; i++) {
    const fill = Math.max(0, Math.min(1, value - i));
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('viewBox', '0 0 16 16');
    svg.setAttribute('aria-hidden', 'true');
    svg.dataset.fill = String(fill);
    svg.innerHTML = `<path d="${heartShape}" fill="#7b5366"/><path d="${heartInset}" fill="#cfabb0"/>`;
    if (fill) {
      svg.innerHTML += `<svg width="${fill * 16}" height="16" overflow="hidden"><path d="${heartShape}" fill="#702844"/><path d="${heartInset}" fill="#e15a6a"/><path d="M4 5h2v2H4z" fill="#ffb29c"/></svg>`;
    }
    container.append(svg);
  }
}

function renderProfile(list) {
  const {photo, appearance} = previewProfiles[list];
  const editable = list === 'own' && visibleProfile !== null;
  document.querySelector('#edit-profile').hidden = !editable;
  document.querySelector('#choose-photo').hidden = !editable;
  renderAppearance(visibleProfile?.appearance ?? appearance, editable);
  document.querySelector('.profile').hidden = false;
  setPortrait(document.querySelector('#profile-photo'), visibleProfile?.appearance?.portrait ?? photo);
  document.querySelector('#profile-name').textContent = visibleProfile?.display_name ?? 'Партнёр';
}

function httpUrl(value) {
  if (!URL.canParse(value)) return null;
  const url = new URL(value);
  return ['http:', 'https:'].includes(url.protocol) && url.host ? url.href : null;
}

function renderWishDetails(card, wish, list) {
  const profile = previewProfiles[list];
  setPortrait(card.querySelector('.wish-avatar'), visibleProfile?.appearance?.portrait ?? profile.photo);
  card.querySelector('.wish-author').textContent = visibleProfile?.display_name ?? 'Партнёр';
  const steps = wish.wish_strength;
  const rating = Number.isInteger(steps) && steps >= 0 && steps <= 10 ? steps / 2 : null;
  renderHearts(card.querySelector('.desire-hearts'), rating);
  if (Number.isSafeInteger(wish.price_kopecks) && wish.price_kopecks >= 0) {
    const price = card.querySelector('.wish-price');
    price.hidden = false;
    if (Number.isSafeInteger(wish.price_max_kopecks)) {
      price.textContent = `${previewRangeStart.format(wish.price_kopecks / 100)}–${previewPrice.format(wish.price_max_kopecks / 100)}`;
    } else {
      price.textContent = wish.price_kopecks === 0 ? 'Бесплатно' : previewPrice.format(wish.price_kopecks / 100);
    }
  }
  const url = httpUrl(wish.url ?? '');
  if (url) {
    const link = card.querySelector('.wish-link');
    link.href = url;
    link.hidden = false;
  }
}

function setPortrait(img, source) {
  img.onerror = () => { img.onerror = null; img.src = 'assets/album-portrait.svg'; };
  img.src = source;
}
function showPortraitDraft() {
  const image = document.querySelector('#portrait-draft');
  image.hidden = !draftPortrait;
  if (draftPortrait) image.src = draftPortrait;
  else image.removeAttribute('src');
}
document.querySelector('#choose-photo').addEventListener('click', () => {
  openProfileEditor();
  if (profileEditor.open) profileUpload.click();
});
document.querySelector('#pick-portrait').addEventListener('click', () => profileUpload.click());
document.querySelector('#clear-portrait').addEventListener('click', () => {
  portraitRequest += 1;
  draftPortrait = null;
  showPortraitDraft();
});
profileUpload.addEventListener('change', async () => {
  const file = profileUpload.files[0];
  profileUpload.value = '';
  if (!file || !profileEditor.open) return;
  const request = ++portraitRequest;
  const status = document.querySelector('#portrait-status');
  try {
    const cropped = await cropJpeg(file, 256, 256);
    if (request !== portraitRequest || !profileEditor.open || savingProfile) return;
    draftPortrait = cropped;
    status.textContent = '';
    showPortraitDraft();
  } catch {
    if (request === portraitRequest && profileEditor.open) status.textContent = 'Не удалось открыть фото. Выбери изображение до 12 МБ.';
  }
});
