const MARK_SVG = {
    X: '<svg class="mark mark-x" viewBox="0 0 100 100" aria-hidden="true"><path d="M28 28 72 72M72 28 28 72"/></svg>',
    O: '<svg class="mark mark-o" viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="24"/></svg>',
};

/**
 * Picks the annotation colour from the modifier keys held during a right click.
 * @param {MouseEvent} event
 * @returns {'blue' | 'red' | 'green' | 'yellow'}
 */
function noteColor(event) {
    if (event.shiftKey) {
        return 'red';
    }
    if (event.ctrlKey || event.metaKey) {
        return 'green';
    }
    if (event.altKey) {
        return 'yellow';
    }
    return 'blue';
}

/**
 * The 9×9 ultimate board: builds its 81 buttons once, then updates them from each view.
 * Right clicks fill cells with a colour for the player's own reasoning.
 */
class Board {
    /**
     * @param {HTMLElement} root Element that receives the nine small boards.
     * @param {(board: number, cell: number) => void} onPlay Called with the clicked playable cell.
     */
    constructor(root, onPlay) {
        this.smalls = [];
        for (let b = 0; b < 9; b++) {
            const element = document.createElement('div');
            element.className = 'small';
            const cells = [];
            for (let c = 0; c < 9; c++) {
                const cell = document.createElement('button');
                cell.type = 'button';
                cell.className = 'cell';
                cell.dataset.board = String(b);
                cell.dataset.cell = String(c);
                cell.dataset.mark = '';
                cell.dataset.note = '';
                cells.push(cell);
            }
            const overlay = document.createElement('div');
            overlay.className = 'small-mark';
            element.append(...cells, overlay);
            root.append(element);
            this.smalls.push({ element, cells, overlay, drawn: '' });
        }
        root.addEventListener('click', (event) => {
            const cell = event.target.closest('.cell');
            if (cell && cell.classList.contains('is-playable')) {
                onPlay(Number(cell.dataset.board), Number(cell.dataset.cell));
            }
        });
        root.addEventListener('contextmenu', (event) => {
            event.preventDefault();
            const cell = event.target.closest('.cell');
            if (cell) {
                const color = noteColor(event);
                cell.dataset.note = cell.dataset.note === color ? '' : color;
            }
        });
    }

    /** Removes every annotation colour. */
    clearNotes() {
        this.smalls.forEach((small) => {
            small.cells.forEach((cell) => {
                cell.dataset.note = '';
            });
        });
    }

    /**
     * Updates every small board and cell from a view.
     * @param {object} view View emitted by the Rust side.
     * @param {boolean} canPlay Whether this app may play right now.
     */
    render(view, canPlay) {
        const ongoing = view.result.kind === 'ongoing';
        const winLine = view.result.kind === 'win' ? view.result.line : [];
        this.smalls.forEach((small, b) => {
            const state = view.small[b];
            const won = state === 'X' || state === 'O' ? state : '';
            const classes = small.element.classList;
            classes.toggle('is-target', ongoing && view.playable[b]);
            classes.toggle('is-won-x', won === 'X');
            classes.toggle('is-won-o', won === 'O');
            classes.toggle('is-draw', state === 'draw');
            classes.toggle('is-winline', winLine.includes(b));
            if (small.drawn !== won) {
                small.overlay.innerHTML = won ? MARK_SVG[won] : '';
                small.drawn = won;
            }
            small.cells.forEach((cell, c) => {
                const mark = view.cells[b][c] ?? '';
                const isLast = view.last !== null && view.last.board === b && view.last.cell === c;
                const playable = canPlay && view.playable[b] && !mark;
                if (cell.dataset.mark !== mark) {
                    cell.innerHTML = mark ? MARK_SVG[mark] : '';
                    cell.dataset.mark = mark;
                    cell.classList.toggle('pop', isLast);
                }
                cell.classList.toggle('is-last', isLast);
                cell.classList.toggle('is-playable', playable);
                cell.tabIndex = playable ? 0 : -1;
                cell.setAttribute('aria-disabled', String(!playable));
                cell.setAttribute('aria-label', `Grille ${b + 1}, case ${c + 1}${mark ? `, ${mark}` : ''}`);
            });
        });
    }
}
