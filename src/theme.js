const THEME_KEY = 'theme';
const systemDark = window.matchMedia('(prefers-color-scheme: dark)');

/**
 * Returns the theme the user picked, if any.
 * @returns {'light' | 'dark' | null}
 */
function storedTheme() {
    const theme = localStorage.getItem(THEME_KEY);
    return theme === 'light' || theme === 'dark' ? theme : null;
}

/**
 * Returns the theme to show: the user's pick, else the system's.
 * @returns {'light' | 'dark'}
 */
function currentTheme() {
    return storedTheme() ?? (systemDark.matches ? 'dark' : 'light');
}

/** Puts the current theme on the page. */
function applyTheme() {
    document.documentElement.dataset.theme = currentTheme();
}

applyTheme();
systemDark.addEventListener('change', applyTheme);
