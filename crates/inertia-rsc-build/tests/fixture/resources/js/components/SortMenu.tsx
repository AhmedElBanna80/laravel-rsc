// A required function: only a Rust action can be passed from an .rsx file.
type Props = {
  options: string[];
  onChange: (value: string) => Promise<number>;
  onClear?: (form: FormData) => void;
};

export default function SortMenu({ options, onChange }: Props) {
  return (
    <select onChange={(event) => void onChange(event.target.value)}>
      {options.map((option) => (
        <option key={option}>{option}</option>
      ))}
    </select>
  );
}
