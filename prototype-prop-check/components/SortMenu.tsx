// PROTOTYPE. A required callback: this component cannot be used from an .rsx file at all.
export default function SortMenu({ options, onChange }: { options: string[]; onChange: (value: string) => void }) {
  return (
    <select onChange={(event) => onChange(event.target.value)}>
      {options.map((option) => (
        <option key={option}>{option}</option>
      ))}
    </select>
  );
}
