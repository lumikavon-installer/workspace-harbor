import { PokeballIcon } from "./PokeballIcon";

export function Pokeball({
  label,
  onClick,
}: {
  label: string;
  onClick: () => void;
}) {
  return (
    <button
      className="pokeball"
      type="button"
      title={label}
      aria-label={label}
      onClick={onClick}
    >
      <PokeballIcon size={58} />
    </button>
  );
}
