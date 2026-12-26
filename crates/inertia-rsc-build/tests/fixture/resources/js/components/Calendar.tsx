// Props that cannot come from Rust: only other client components can use it.
export default function Calendar({ day, format }: { day: Date; format?: (day: Date) => string }) {
  return <time>{format ? format(day) : day.toISOString()}</time>;
}
