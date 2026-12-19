export const PASSWORD_COOKIE = 'chess_password';
export const PLAYER_COOKIE = 'chess_player';

const TEN_YEARS_IN_SECONDS = 10 * 365 * 24 * 60 * 60;

// Values are stored unencoded, so the password must contain only letters and digits.
export function getCookie(name: string): string | null {
  const entry = document.cookie.split('; ').find((item) => item.startsWith(`${name}=`));
  return entry ? entry.slice(name.length + 1) : null;
}

export function setCookie(name: string, value: string): void {
  document.cookie = `${name}=${value}; Path=/; Max-Age=${TEN_YEARS_IN_SECONDS}`;
}

export function clearCookie(name: string): void {
  document.cookie = `${name}=; Path=/; Max-Age=0`;
}

// Browsers cap cookie lifetime (Chrome at 400 days), so each visit re-issues existing cookies to extend them.
export function renewCookie(name: string): void {
  const value = getCookie(name);
  if (value !== null) setCookie(name, value);
}
