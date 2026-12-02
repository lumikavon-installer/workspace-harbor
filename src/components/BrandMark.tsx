export function BrandMark({
  size = "md",
}: {
  size?: "xs" | "sm" | "md" | "lg";
}) {
  return (
    <span className={`brand-glyph ${size}`} aria-hidden="true">
      W
    </span>
  );
}
