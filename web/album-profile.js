'use strict';

// Appearance is device-local until the server exposes account profiles.
const previewProfiles = {
  own: {name: 'Мой профиль', photo: 'local-reference-assets/demo-Elliott.png', appearance: {scene: 'coast', tone: 'honey', message: '', banner: 'waves', skill: '', items: ['', '', '']}},
  partner: {name: 'Партнёр', photo: 'local-reference-assets/demo-Leah.png', appearance: {scene: 'coast', tone: 'honey', message: '', banner: 'waves', skill: '', items: ['', '', '']}},
};
const profileUpload = document.querySelector('#profile-upload');
const albumTheme = document.querySelector('#album-theme');
const themeKey = 'wishlist-album-theme';
const initialTheme = 'rose';
let selectedTheme = initialTheme;
try {
  const savedTheme = localStorage.getItem(themeKey);
  if ([...albumTheme.options].some(option => option.value === savedTheme)) selectedTheme = savedTheme;
} catch { /* The theme is still selectable without storage. */ }
function applyTheme() {
  albumTheme.value = selectedTheme;
  document.body.dataset.theme = selectedTheme;
}
applyTheme();
window.addEventListener('pageshow', applyTheme);
albumTheme.addEventListener('change', () => {
  selectedTheme = albumTheme.value;
  applyTheme();
  try { localStorage.setItem(themeKey, selectedTheme); } catch { /* Keep the choice for this tab. */ }
});
const profileEditor = document.querySelector('#profile-editor');
const profileForm = document.querySelector('#profile-form');
const profilePanel = document.querySelector('.profile-panel');
const profileNote = document.querySelector('#profile-note');
const scenes = [...profileForm.elements.scene.options].map(option => option.value);
const tones = [...profileForm.elements.tone].map(input => input.value);
const appearanceKey = 'wishlist-local-profile-appearance';
const ownAppearance = previewProfiles.own.appearance;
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
let bannerRequest = 0;
const validChoice = (select, value) => [...select.options].some(option => option.value === value);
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
{
  const appearance = ownAppearance;
  try {
    const saved = JSON.parse(localStorage.getItem(appearanceKey));
    const scene = saved?.scene;
    if (scenes.includes(scene)) appearance.scene = scene;
    if (tones.includes(saved?.tone)) appearance.tone = saved.tone;
    if (typeof saved?.message === 'string') appearance.message = saved.message.slice(0, 120);
    if (typeof saved?.customBanner === 'string' && saved.customBanner.length < 300000 && /^data:image\/jpeg;base64,[A-Za-z0-9+/]+=*$/.test(saved.customBanner)) {
      appearance.customBanner = saved.customBanner;
    }
    if (validChoice(bannerSelect, saved?.banner) && (saved.banner !== 'custom' || appearance.customBanner)) appearance.banner = saved.banner;
    if (validChoice(skillSelect, saved?.skill)) appearance.skill = saved.skill;
    if (Array.isArray(saved?.items)) appearance.items = appearance.items.map((_, i) => {
      const id = saved.items[i] === 'star' ? 'stardrop' : saved.items[i];
      return items.has(id) ? id : '';
    });
  } catch { /* Both lists remain usable without browser storage. */ }
}

function renderItem(cell, id) {
  cell.replaceChildren();
  const item = items.get(id);
  if (!item) return;
  const [, asset] = item;
  const sprite = new Image(24, 24);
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

function renderAppearance({scene, tone, message, banner, customBanner, skill, items: shelfItems}, editable) {
  document.body.dataset.scene = scene;
  profilePanel.dataset.palette = tone;
  profileNote.textContent = message;
  profileNote.hidden = !message;
  const bannerElement = document.querySelector('#profile-banner');
  renderBanner(bannerElement, banner, customBanner);
  bannerElement.setAttribute('aria-label', bannerSelect.querySelector(`option[value="${banner}"]`).textContent);
  const skillElement = document.querySelector('#profile-skill');
  skillElement.hidden = !skill;
  if (skill) {
    skillElement.querySelector('img').src = `local-reference-assets/skill-${skill}.png`;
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
  if (activeList !== 'own') return;
  bannerRequest += 1;
  profileForm.elements.scene.value = ownAppearance.scene;
  profileForm.elements.tone.value = ownAppearance.tone;
  profileForm.elements.message.value = ownAppearance.message;
  draftBanner = ownAppearance.customBanner ?? '';
  customBannerOption.disabled = !draftBanner;
  bannerStatus.textContent = '';
  bannerSelect.value = ownAppearance.banner;
  skillSelect.value = ownAppearance.skill;
  spriteSelects.forEach((select, i) => { select.value = ownAppearance.items[i]; });
  updateAppearancePreview();
  profileEditor.showModal();
  if (slot !== undefined) spriteSelects[slot].focus();
}
document.querySelector('#edit-profile').addEventListener('click', () => openProfileEditor());
document.querySelector('#choose-banner').addEventListener('click', () => bannerUpload.click());

bannerUpload.addEventListener('change', async () => {
  const file = bannerUpload.files[0];
  if (!file) return;
  bannerUpload.value = '';
  const request = ++bannerRequest;
  try {
    if (file.size > 12_000_000) throw Error('Image exceeds the preview limit');
    const bitmap = await createImageBitmap(file);
    const canvas = document.createElement('canvas');
    canvas.width = 480;
    canvas.height = 150;
    const scale = Math.max(canvas.width / bitmap.width, canvas.height / bitmap.height);
    const width = bitmap.width * scale, height = bitmap.height * scale;
    const context = canvas.getContext('2d');
    context.fillStyle = '#352a32';
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.drawImage(bitmap, (canvas.width - width) / 2, (canvas.height - height) / 2, width, height);
    bitmap.close();
    if (request !== bannerRequest || !profileEditor.open) return;
    draftBanner = canvas.toDataURL('image/jpeg', .88);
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
profileForm.addEventListener('submit', event => {
  event.preventDefault();
  if (activeList !== 'own') return;
  Object.assign(ownAppearance, {
    scene: profileForm.elements.scene.value,
    tone: profileForm.elements.tone.value,
    message: profileForm.elements.message.value.trim(),
    banner: bannerSelect.value, skill: skillSelect.value, items: spriteSelects.map(select => select.value),
    customBanner: draftBanner,
  });
  try { localStorage.setItem(appearanceKey, JSON.stringify(ownAppearance)); } catch { /* Keep the session state. */ }
  profileEditor.close();
  renderAppearance(ownAppearance, true);
  document.querySelector('#edit-profile').focus({preventScroll: true});
});
const photoError = document.querySelector('#photo-error');
const previewPrice = new Intl.NumberFormat('ru-RU', {style: 'currency', currency: 'RUB'});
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
  const {name, photo} = previewProfiles[list];
  document.querySelector('#edit-profile').hidden = list !== 'own';
  document.querySelector('#choose-photo').hidden = list !== 'own';
  renderAppearance(previewProfiles[list].appearance, list === 'own');
  document.querySelector('.profile').hidden = false;
  document.querySelector('#profile-photo').src = photo;
  document.querySelector('#profile-name').textContent = name;
}

function httpUrl(value) {
  if (!URL.canParse(value)) return null;
  const url = new URL(value);
  return ['http:', 'https:'].includes(url.protocol) && url.host ? url.href : null;
}

function renderWishDetails(card, wish, list) {
  const profile = previewProfiles[list];
  card.querySelector('.wish-avatar').src = profile.photo;
  card.querySelector('.wish-author').textContent = profile.name;
  const rating = Number.isFinite(wish.hearts) && wish.hearts >= 0 && wish.hearts <= 5 ? wish.hearts : null;
  renderHearts(card.querySelector('.desire-hearts'), rating);
  if (Number.isSafeInteger(wish.price_kopecks) && wish.price_kopecks >= 0) {
    const price = card.querySelector('.wish-price');
    price.hidden = false;
    price.textContent = wish.price_kopecks === 0 ? 'Бесплатно' : previewPrice.format(wish.price_kopecks / 100);
  }
  const url = httpUrl(wish.url ?? '');
  if (url) {
    const link = card.querySelector('.wish-link');
    link.href = url;
    link.hidden = false;
  }
}

document.querySelector('#choose-photo').addEventListener('click', () => profileUpload.click());
profileUpload.addEventListener('change', async () => {
  const file = profileUpload.files[0];
  if (!file || activeList !== 'own') return;
  const list = activeList;
  const profile = previewProfiles[list];
  const photo = URL.createObjectURL(file);
  const img = new Image();
  img.src = photo;
  try {
    await img.decode();
    if (profile.photo.startsWith('blob:')) URL.revokeObjectURL(profile.photo);
    profile.photo = photo;
    photoError.textContent = '';
    if (list === activeList) render();
  } catch {
    URL.revokeObjectURL(photo);
    photoError.textContent = 'Не удалось открыть выбранное фото.';
  } finally {
    profileUpload.value = '';
  }
});
