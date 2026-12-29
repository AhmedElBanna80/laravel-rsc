// `</Card>` for the tag that ends right here, if it ends one that has content.
const TAG = /(?:^|[^\w:)\]])<([A-Za-z][\w.-]*)(?:\s(?:[^<>"{}]|"[^"]*"|\{(?:[^{}"]|"[^"]*"|\{[^{}]*\})*\})*)?>$/;

/** `before`: the text up to and with the `>` that was typed. */
exports.closingTag = (before, after) => {
  if (/[/=-]>$|<\w+\s+as\s[^<]*>$|\b(?:impl|for|fn)\s*<[^<]*>$|(?:^|\s)\/\/[^\n]*$/.test(before)) return undefined;
  const name = TAG.exec(before.slice(-2000))?.[1];
  return name && !after.startsWith(`</${name}`) ? `</${name}>` : undefined;
};
