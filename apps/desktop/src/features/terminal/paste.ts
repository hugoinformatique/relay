/** Texte collé, sans caractère de contrôle : seuls restent la tabulation et les retours à la ligne. */
export function pasted(text: string): string {
  // eslint-disable-next-line no-control-regex
  return text.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f]/g, "");
}
