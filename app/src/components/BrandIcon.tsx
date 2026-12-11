import day from "../assets/brand-day.svg";
import night from "../assets/brand-night.svg";

/**
 * The in-app logo, following the theme: Daylight in light, Night Beam in dark (D-061).
 * Two <img>, not inline SVG: each icon uses gradients by id, and with two inline copies (one
 * hidden) WebKit can resolve the visible one's gradients to the hidden copy and draw nothing.
 * Decorative: the platform title beside it names the app. One-colour uses keep PharosMark.
 */
export function BrandIcon(props: { class?: string }) {
  return (
    <span class={`brand-icon ${props.class ?? ""}`.trim()} aria-hidden="true">
      <img class="brand-day" src={day} alt="" />
      <img class="brand-night" src={night} alt="" />
    </span>
  );
}
