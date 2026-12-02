export function PokeballIcon({
  size = 28,
  className = "",
}: {
  size?: number | string;
  className?: string;
}) {
  return (
    <svg
      viewBox="0 0 64 64"
      width={size}
      height={size}
      className={className}
      aria-hidden="true"
    >
      <circle
        cx="32"
        cy="32"
        r="28"
        fill="#f7f8fa"
        stroke="#16232e"
        strokeWidth="3.5"
      />
      <path
        d="M4 32a28 28 0 0 1 56 0Z"
        fill="#e8483a"
        stroke="#16232e"
        strokeWidth="3.5"
        strokeLinejoin="round"
      />
      <path
        d="M4.4 32h55.2"
        stroke="#16232e"
        strokeWidth="3.5"
        strokeLinecap="round"
      />
      <ellipse
        cx="22"
        cy="17"
        rx="8.5"
        ry="4.2"
        fill="#fff"
        opacity=".34"
        transform="rotate(-28 22 17)"
      />
      <circle
        cx="32"
        cy="32"
        r="10.5"
        fill="#f7f8fa"
        stroke="#16232e"
        strokeWidth="3.5"
      />
      <path
        d="M32 25.5l1.65 4.35L38 31.5l-4.35 1.65L32 37.5l-1.65-4.35L26 31.5l4.35-1.65Z"
        fill="#245b85"
      />
      <path
        d="M32 21.5a10.5 10.5 0 0 0-10.5 10.5"
        fill="none"
        stroke="#16232e"
        strokeWidth="1.4"
        opacity=".35"
      />
    </svg>
  );
}
