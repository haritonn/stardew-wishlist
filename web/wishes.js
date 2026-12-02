'use strict';

const $ = selector => document.querySelector(selector);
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
let wishes = [];
let saving = false;

function render() {
  cards.replaceChildren();
  for (const wish of wishes) {
    const card = $('#card-template').content.cloneNode(true);
    card.querySelector('.wish-kind').textContent = wish.category === 'together' ? 'Вместе' : 'Подарок';
    card.querySelector('h3').textContent = wish.name;
    const note = card.querySelector('.note');
    note.hidden = !wish.note;
    if (wish.note) note.textContent = `«${wish.note}»`;
    cards.append(card);
  }
  $('#count').textContent = `${wishes.length} ${wishWords[plural.select(wishes.length)]}`;
  listStatus.textContent = wishes.length ? '' : 'Пока нет желаний. Добавь первое!';
  listStatus.hidden = wishes.length > 0;
}

async function loadWishes() {
  add.disabled = true;
  retry.hidden = true;
  listStatus.hidden = false;
  listStatus.textContent = 'Загружаем желания…';
  try {
    const response = await fetch('/wishes');
    if (!response.ok) throw new Error(`GET /wishes: ${response.status}`);
    const items = await response.json();
    if (!Array.isArray(items)) throw new Error('Expected a list of wishes');
    wishes = items.reverse(); // The API returns oldest first; show newest first.
    render();
    add.disabled = false;
  } catch {
    listStatus.textContent = 'Не удалось загрузить желания.';
    retry.hidden = false;
  }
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
retry.addEventListener('click', loadWishes);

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
