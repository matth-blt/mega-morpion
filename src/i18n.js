/** Language of the interface: French when the system asks for it, English otherwise. */
const LANG = (navigator.language || 'en').toLowerCase().startsWith('fr') ? 'fr' : 'en';

const STRINGS = {
    fr: {
        subtitle: 'Le morpion dans le morpion',
        local: 'Partie locale',
        host: 'Créer une partie',
        join: 'Rejoindre',
        theme: 'Changer de thème',
        gameCode: 'Code de la partie',
        thisMachine: (ip) => `Adresse de cette machine : ${ip}`,
        waitingPlayer: "En attente d'un joueur…",
        cancel: 'Annuler',
        char: (n) => `Caractère ${n}`,
        find: 'Chercher',
        searching: 'Recherche…',
        hostAddress: "Adresse de l'hôte",
        connect: 'Connecter',
        back: 'Retour',
        foundOnNetwork: 'Partie trouvée sur le réseau.',
        foundFromCode: 'Adresse déduite du code : vérifie-la.',
        roundsX: 'Manches gagnées par X',
        roundsO: 'Manches gagnées par O',
        rematch: 'Revanche',
        menu: 'Menu',
        quit: 'Retour au menu',
        turnPill: "Joueur dont c'est le tour",
        round: 'Manche',
        connecting: 'Connexion…',
        winsRound: 'gagne la manche',
        markWinsRound: (mark) => `${mark} gagne la manche`,
        draw: 'Match nul',
        turnOf: (mark) => `Au tour de ${mark}`,
        yourTurn: 'À toi de jouer',
        peerThinking: "L'adversaire réfléchit…",
        you: (mark) => `Toi : ${mark}`,
        localGame: 'Partie locale',
        draws: (n) => `${n} nul${n > 1 ? 's' : ''}`,
        clickToQuit: 'Clique encore pour quitter la partie',
        waitingPeer: "En attente de l'adversaire…",
        peerWantsRematch: "L'adversaire veut une revanche",
        cell: (board, cell, mark) => `Grille ${board}, case ${cell}${mark ? `, ${mark}` : ''}`,
        no_network: 'Pas de réseau local',
        bad_code: 'Code invalide (6 caractères)',
        bad_ip: 'Adresse IP invalide',
        no_game: 'Aucune partie en cours',
        waiting_for_peer: "En attente d'un joueur",
        already_hosting: 'Une partie est déjà ouverte sur cette machine',
        host_failed: "Impossible d'ouvrir la partie",
        unreachable: "Hôte introuvable. Vérifie l'IP et que vous êtes sur le même Wi-Fi.",
        wrong_code: 'Code incorrect pour cet hôte',
        version_mismatch: "Versions de l'app différentes",
        game_full: 'Partie déjà complète',
        bad_reply: "Réponse inattendue de l'hôte",
        not_your_turn: "Ce n'est pas ton tour",
        illegal_move: 'Coup impossible',
        peer_left: "L'adversaire a quitté la partie",
        too_many_attempts: 'Partie fermée : trop de tentatives avec un mauvais code. Crée une nouvelle partie.',
    },
    en: {
        subtitle: 'Tic-tac-toe inside tic-tac-toe',
        local: 'Local game',
        host: 'Create a game',
        join: 'Join',
        theme: 'Switch theme',
        gameCode: 'Game code',
        thisMachine: (ip) => `This computer's address: ${ip}`,
        waitingPlayer: 'Waiting for a player…',
        cancel: 'Cancel',
        char: (n) => `Character ${n}`,
        find: 'Search',
        searching: 'Searching…',
        hostAddress: 'Host address',
        connect: 'Connect',
        back: 'Back',
        foundOnNetwork: 'Game found on the network.',
        foundFromCode: 'Address worked out from the code: check it.',
        roundsX: 'Rounds won by X',
        roundsO: 'Rounds won by O',
        rematch: 'Rematch',
        menu: 'Menu',
        quit: 'Back to menu',
        turnPill: 'Player whose turn it is',
        round: 'Round',
        connecting: 'Connecting…',
        winsRound: 'wins the round',
        markWinsRound: (mark) => `${mark} wins the round`,
        draw: 'Draw',
        turnOf: (mark) => `${mark} to play`,
        yourTurn: 'Your turn',
        peerThinking: 'Your opponent is thinking…',
        you: (mark) => `You: ${mark}`,
        localGame: 'Local game',
        draws: (n) => `${n} draw${n > 1 ? 's' : ''}`,
        clickToQuit: 'Click again to leave the game',
        waitingPeer: 'Waiting for your opponent…',
        peerWantsRematch: 'Your opponent wants a rematch',
        cell: (board, cell, mark) => `Grid ${board}, cell ${cell}${mark ? `, ${mark}` : ''}`,
        no_network: 'No local network',
        bad_code: 'Invalid code (6 characters)',
        bad_ip: 'Invalid IP address',
        no_game: 'No game in progress',
        waiting_for_peer: 'Waiting for a player',
        already_hosting: 'A game is already open on this computer',
        host_failed: 'Could not open the game',
        unreachable: 'Host not found. Check the IP and that you are on the same Wi-Fi.',
        wrong_code: 'Wrong code for this host',
        version_mismatch: 'Different app versions',
        game_full: 'Game already full',
        bad_reply: 'Unexpected reply from the host',
        not_your_turn: 'Not your turn',
        illegal_move: 'Illegal move',
        peer_left: 'Your opponent left the game',
        too_many_attempts: 'Game closed: too many attempts with a wrong code. Create a new game.',
    },
};

/**
 * Returns the text for `key` in the interface language.
 * @param {string} key
 * @param {...(string | number | null)} args - values for texts that take some
 * @returns {string} the text, or `key` itself when it has none
 */
function t(key, ...args) {
    const text = STRINGS[LANG][key];
    if (text === undefined) {
        return String(key);
    }
    return typeof text === 'function' ? text(...args) : text;
}

/** Translates the static page: `data-i18n` sets the text, `data-i18n-label` the accessible name. */
function translatePage() {
    document.documentElement.lang = LANG;
    document.querySelectorAll('[data-i18n]').forEach((element) => {
        element.textContent = t(element.dataset.i18n);
    });
    document.querySelectorAll('[data-i18n-label]').forEach((element) => {
        element.setAttribute('aria-label', t(element.dataset.i18nLabel));
    });
    document.querySelectorAll('#join-code input').forEach((input, index) => {
        input.setAttribute('aria-label', t('char', index + 1));
    });
}
