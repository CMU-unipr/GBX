export interface Command {
  id: string;
  label: string;
  desc: string;
  aliases?: readonly string[];
}

function normalize(text: string): string {
  return text.toLowerCase().normalize('NFKD').replace(/\p{M}/gu, '').replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
}

export function searchCommands<T extends Command>(commands: readonly T[], query: string, recent: readonly string[] = []): T[] {
  const clean = normalize(query);
  if (!clean) {
    const ids = new Set(recent);
    return [...recent.flatMap((id, i) => {
      const match = commands.find((command) => command.id === id);
      return match && recent.indexOf(id) === i ? [match] : [];
    }), ...commands.filter((command) => !ids.has(command.id))];
  }
  const tokens = clean.split(' ');
  return commands.flatMap((command) => {
    const label = normalize(command.label);
    const aliases = (command.aliases ?? []).map(normalize);
    const key = [label, ...aliases, normalize(command.desc)].join(' ');
    if (!tokens.every((token) => key.includes(token))) return [];
    const score = label === clean ? 0 : label.startsWith(clean) ? 1 :
      aliases.some((alias) => alias === clean) ? 2 : tokens.every((token) => label.includes(token)) ? 3 : 4;
    return [{ command, score }];
  }).sort((a, b) => a.score - b.score).map(({ command }) => command);
}

export function recentCommand(previous: readonly string[], id: string): string[] {
  return [id, ...previous.filter((value) => value !== id)].slice(0, 5);
}
