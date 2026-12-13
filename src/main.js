const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (selector) => document.querySelector(selector);

const state = { screen: 'home', view: null, peerGone: null };
const codeInputs = [...document.querySelectorAll('#join-code input')];
const board = new Board($('#board'), (b, c) => {
    invoke('play', { board: b, cell: c }).catch(() => {});
});
let quitTimer = 0;
let shownRound = 0;

/**
 * Shows one screen and hides the others.
 * @param {'home' | 'wait' | 'join' | 'game'} screen
 */
function show(screen) {
    state.screen = screen;
    document.querySelectorAll('.screen').forEach((element) => {
        element.hidden = element.id !== `screen-${screen}`;
    });
    $('.theme-toggle').hidden = screen === 'game';
}

/**
 * Shows `message` in the error paragraph `id`, or hides it when `message` is empty.
 * @param {string} id
 * @param {string | null} message
 */
function setError(id, message) {
    const element = document.getElementById(id);
    element.textContent = message ?? '';
    element.hidden = !message;
}

async function startLocal() {
    state.peerGone = null;
    state.view = await invoke('start_local');
    show('game');
    render();
}

async function hostGame() {
    setError('home-error', null);
    try {
        const info = await invoke('host_game');
        $('#wait-code').replaceChildren(...[...info.code].map((char) => {
            const element = document.createElement('span');
            element.className = char === '-' ? 'chip-sep' : 'chip';
            element.textContent = char === '-' ? '' : char;
            return element;
        }));
        $('#wait-ip').textContent = t('thisMachine', info.ip);
        state.peerGone = null;
        state.view = null;
        show('wait');
    } catch (error) {
        setError('home-error', t(error));
    }
}

function openJoin() {
    codeInputs.forEach((input) => {
        input.value = '';
    });
    resetFound();
    show('join');
    codeInputs[0].focus();
}

function resetFound() {
    $('#join-found').hidden = true;
    setError('join-error', null);
}

function readCode() {
    return codeInputs.map((input) => input.value).join('');
}

/**
 * Spreads typed or pasted characters over the code boxes, starting at box `from`.
 * @param {string} text
 * @param {number} from
 */
function fillCode(text, from) {
    const chars = text.toUpperCase().replace(/[^0-9A-Z]/g, '');
    let index = from;
    for (const char of chars) {
        if (index >= codeInputs.length) {
            break;
        }
        codeInputs[index].value = char;
        index += 1;
    }
    codeInputs[Math.min(index, codeInputs.length - 1)].focus();
    resetFound();
}

async function findHost() {
    setError('join-error', null);
    const code = readCode();
    if (code.length !== 6) {
        setError('join-error', t('bad_code'));
        return;
    }
    const button = $('[data-action="find"]');
    button.disabled = true;
    button.textContent = t('searching');
    try {
        const found = await invoke('find_host', { code });
        $('#join-ip').value = found.ip;
        $('#join-source').textContent = t(found.source === 'network' ? 'foundOnNetwork' : 'foundFromCode');
        $('#join-found').hidden = false;
        $('[data-action="connect"]').focus();
    } catch (error) {
        setError('join-error', t(error));
    } finally {
        button.disabled = false;
        button.textContent = t('find');
    }
}

async function joinGame() {
    setError('join-error', null);
    const button = $('[data-action="connect"]');
    button.disabled = true;
    state.peerGone = null;
    state.view = null;
    try {
        await invoke('join_game', { code: readCode(), ip: $('#join-ip').value });
        show('game');
        render();
    } catch (error) {
        setError('join-error', t(error));
    } finally {
        button.disabled = false;
    }
}

function backToMenu() {
    invoke('leave');
    state.view = null;
    state.peerGone = null;
    shownRound = 0;
    board.clearNotes();
    show('home');
}

function quitGame() {
    const view = state.view;
    const button = $('[data-action="quit"]');
    const risky = view && view.mode !== 'local' && view.result.kind === 'ongoing' && !state.peerGone;
    if (risky && !button.classList.contains('is-armed')) {
        button.classList.add('is-armed');
        $('#game-sub').textContent = t('clickToQuit');
        quitTimer = setTimeout(() => {
            button.classList.remove('is-armed');
            render();
        }, 2500);
        return;
    }
    clearTimeout(quitTimer);
    button.classList.remove('is-armed');
    backToMenu();
}

function askRematch() {
    invoke('rematch').catch(() => {});
}

function toggleTheme() {
    const theme = currentTheme() === 'dark' ? 'light' : 'dark';
    localStorage.setItem(THEME_KEY, theme);
    applyTheme();
    invoke('set_theme', { theme }).catch(() => {});
}

/**
 * Builds the headline under the scores.
 * @param {object} view
 * @param {boolean} myTurn
 * @returns {string}
 */
function statusText(view, myTurn) {
    if (state.peerGone) {
        return t(state.peerGone);
    }
    if (view.result.kind === 'win') {
        return t('markWinsRound', view.result.winner);
    }
    if (view.result.kind === 'draw') {
        return t('draw');
    }
    if (view.mode === 'local') {
        return t('turnOf', view.turn);
    }
    return t(myTurn ? 'yourTurn' : 'peerThinking');
}

/**
 * Builds the small line under the headline: who you are and the draw count.
 * @param {object} view
 * @returns {string}
 */
function subText(view) {
    const parts = [view.me ? t('you', view.me) : t('localGame')];
    if (view.score.draws > 0) {
        parts.push(t('draws', view.score.draws));
    }
    return parts.join(' · ');
}

function renderBanner(view) {
    const ongoing = view.result.kind === 'ongoing';
    const banner = $('#banner');
    banner.hidden = ongoing && !state.peerGone;
    $('#game-foot').hidden = !banner.hidden;
    if (banner.hidden) {
        return;
    }
    const title = $('#banner-title');
    const note = $('#banner-note');
    const rematch = $('[data-action="rematch"]');
    if (state.peerGone) {
        title.textContent = t(state.peerGone);
        note.textContent = '';
        rematch.hidden = true;
        return;
    }
    if (view.result.kind === 'win') {
        title.innerHTML = `${MARK_SVG[view.result.winner]}<span></span>`;
        title.lastElementChild.textContent = t('winsRound');
    } else {
        title.textContent = t('draw');
    }
    rematch.hidden = false;
    rematch.disabled = view.rematch.me;
    if (view.rematch.me) {
        note.textContent = t('waitingPeer');
    } else if (view.rematch.peer) {
        note.textContent = t('peerWantsRematch');
    } else {
        note.textContent = '';
    }
}

function render() {
    const view = state.view;
    if (!view) {
        $('#game-status').textContent = t('connecting');
        return;
    }
    const ongoing = view.result.kind === 'ongoing';
    const myTurn = view.mode === 'local' || view.turn === view.me;
    if (view.round !== shownRound) {
        shownRound = view.round;
        board.clearNotes();
    }
    board.render(view, ongoing && !state.peerGone && myTurn);
    $('#score-x').textContent = view.score.X;
    $('#score-o').textContent = view.score.O;
    $('#round-number').textContent = view.round;
    $('#turn-pill').dataset.turn = ongoing ? view.turn : (view.result.winner ?? '');
    $('#game-status').textContent = statusText(view, myTurn);
    if (!$('[data-action="quit"]').classList.contains('is-armed')) {
        $('#game-sub').textContent = subText(view);
    }
    renderBanner(view);
}

const actions = {
    local: startLocal,
    host: hostGame,
    join: openJoin,
    find: findHost,
    connect: joinGame,
    menu: backToMenu,
    quit: quitGame,
    rematch: askRematch,
    theme: toggleTheme,
};

document.addEventListener('click', (event) => {
    const button = event.target.closest('[data-action]');
    if (button && !button.disabled) {
        actions[button.dataset.action]();
    }
});

codeInputs.forEach((input, index) => {
    input.addEventListener('input', () => {
        const typed = input.value;
        input.value = '';
        fillCode(typed, index);
    });
    input.addEventListener('keydown', (event) => {
        if (event.key === 'Backspace' && !input.value && index > 0) {
            event.preventDefault();
            codeInputs[index - 1].value = '';
            codeInputs[index - 1].focus();
            resetFound();
        } else if (event.key === 'Enter') {
            findHost();
        }
    });
    input.addEventListener('paste', (event) => {
        event.preventDefault();
        fillCode(event.clipboardData.getData('text'), index);
    });
});

document.addEventListener('contextmenu', (event) => {
    if (state.screen === 'game' && !event.defaultPrevented) {
        event.preventDefault();
        board.clearNotes();
    }
});

document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && state.screen === 'game') {
        board.clearNotes();
    }
});

$('#join-ip').addEventListener('keydown', (event) => {
    if (event.key === 'Enter') {
        joinGame();
    }
});

listen('view', (event) => {
    state.view = event.payload;
    if (state.screen === 'wait' || state.screen === 'join') {
        show('game');
    }
    if (state.screen === 'game') {
        render();
    }
});

listen('host_stopped', (event) => {
    if (state.screen === 'wait') {
        state.view = null;
        show('home');
        setError('home-error', t(event.payload));
    }
});

listen('peer_left', (event) => {
    state.peerGone = event.payload;
    if (state.screen === 'game') {
        render();
    }
});

translatePage();
invoke('set_theme', { theme: storedTheme() }).catch(() => {});

invoke('get_view').then((view) => {
    if (view) {
        state.view = view;
        show('game');
        render();
    }
});
