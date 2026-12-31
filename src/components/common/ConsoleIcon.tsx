import { getSystemVisual, type ConsoleSilhouette } from "../../domain/systemVisuals";

interface ConsoleIconProps {
  systemName: string;
  catalogId?: string | null;
  className?: string;
}

export function ConsoleIcon({ systemName, catalogId, className = "w-6 h-6" }: ConsoleIconProps) {
  const { accentHex, silhouette } = getSystemVisual(systemName, catalogId);
  return (
    <svg
      viewBox="0 0 48 48"
      fill="none"
      className={className}
      aria-hidden="true"
      style={{ color: accentHex }}
    >
      {renderSilhouette(silhouette)}
    </svg>
  );
}

function renderSilhouette(silhouette: ConsoleSilhouette) {
  switch (silhouette) {
    case "nes":
      return (
        <>
          <rect
            x="6"
            y="15"
            width="36"
            height="18"
            rx="3"
            stroke="currentColor"
            strokeWidth="2.4"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <path
            d="M16 20v8M12 24h8"
            stroke="currentColor"
            strokeWidth="2.4"
            strokeLinecap="round"
          />
          <circle cx="31" cy="25" r="2.3" fill="currentColor" />
          <circle cx="37" cy="23" r="2.3" fill="currentColor" />
        </>
      );
    case "snes":
    case "genesis":
    case "saturn":
      return (
        <>
          <path
            d="M13 16h22c6 0 9 5 9 10s-3 8-7 8c-3 0-5-2-7-4H18c-2 2-4 4-7 4-4 0-7-3-7-8s3-10 9-10Z"
            stroke="currentColor"
            strokeWidth="2.2"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <path
            d="M14 21v6M11 24h6"
            stroke="currentColor"
            strokeWidth="2.2"
            strokeLinecap="round"
          />
          <circle cx="33" cy="21" r="1.8" fill="currentColor" />
          <circle cx="37" cy="24" r="1.8" fill="currentColor" />
          <circle cx="33" cy="27" r="1.8" fill="currentColor" />
          <circle cx="29" cy="24" r="1.8" fill="currentColor" />
        </>
      );
    case "n64":
      return (
        <>
          <path
            d="M9 19c0-4 4-6 8-6h14c4 0 8 2 8 6l2 14c0 3-2 4-4 4s-4-3-5-8h-3l-2 9c-.4 2-2 3-3 3s-2.6-1-3-3l-2-9h-3c-1 5-3 8-5 8s-4-1-4-4l2-14Z"
            stroke="currentColor"
            strokeWidth="2.1"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <circle cx="24" cy="23" r="3" fill="currentColor" />
        </>
      );
    case "gamecube":
      return (
        <>
          <rect
            x="10"
            y="13"
            width="28"
            height="24"
            rx="4"
            stroke="currentColor"
            strokeWidth="2.3"
            fill="currentColor"
            fillOpacity="0.12"
          />
          <circle cx="24" cy="23" r="7" stroke="currentColor" strokeWidth="2" />
          <path
            d="M16 13v-2a3 3 0 0 1 3-3h10a3 3 0 0 1 3 3v2"
            stroke="currentColor"
            strokeWidth="2.2"
          />
        </>
      );
    case "wii":
      return (
        <>
          <rect
            x="17"
            y="6"
            width="14"
            height="36"
            rx="4"
            stroke="currentColor"
            strokeWidth="2.3"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <circle cx="24" cy="18" r="3.5" stroke="currentColor" strokeWidth="2" />
          <path d="M24 27v6M21 30h6" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
        </>
      );
    case "gameboy":
      return (
        <>
          <rect
            x="12"
            y="6"
            width="24"
            height="36"
            rx="4"
            stroke="currentColor"
            strokeWidth="2.3"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <rect
            x="16"
            y="10"
            width="16"
            height="12"
            rx="1.5"
            stroke="currentColor"
            strokeWidth="2"
            fill="currentColor"
            fillOpacity="0.18"
          />
          <path
            d="M19 28v6M16 31h6"
            stroke="currentColor"
            strokeWidth="2.2"
            strokeLinecap="round"
          />
          <circle cx="29" cy="32" r="1.8" fill="currentColor" />
          <circle cx="32.5" cy="29.5" r="1.8" fill="currentColor" />
        </>
      );
    case "gba":
    case "psp":
    case "handheld":
      return (
        <>
          <rect
            x="4"
            y="13"
            width="40"
            height="22"
            rx="10"
            stroke="currentColor"
            strokeWidth="2.3"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <rect
            x="15"
            y="17"
            width="18"
            height="14"
            rx="2"
            stroke="currentColor"
            strokeWidth="2"
            fill="currentColor"
            fillOpacity="0.18"
          />
          <path d="M10 21v6M7 24h6" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" />
          <circle cx="38" cy="23" r="1.7" fill="currentColor" />
          <circle cx="35.5" cy="26" r="1.7" fill="currentColor" />
        </>
      );
    case "ds":
      return (
        <>
          <rect
            x="11"
            y="7"
            width="26"
            height="16"
            rx="3"
            stroke="currentColor"
            strokeWidth="2.1"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <rect
            x="11"
            y="25"
            width="26"
            height="16"
            rx="3"
            stroke="currentColor"
            strokeWidth="2.1"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <rect
            x="16"
            y="10"
            width="16"
            height="10"
            rx="1"
            fill="currentColor"
            fillOpacity="0.22"
          />
          <rect
            x="16"
            y="28"
            width="16"
            height="10"
            rx="1"
            fill="currentColor"
            fillOpacity="0.22"
          />
        </>
      );
    case "ps1":
    case "ps2":
    case "dreamcast":
    case "disc":
      return (
        <>
          <circle
            cx="24"
            cy="24"
            r="17"
            stroke="currentColor"
            strokeWidth="2.3"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <circle cx="24" cy="24" r="6" stroke="currentColor" strokeWidth="2" />
          <circle cx="24" cy="24" r="2" fill="currentColor" />
        </>
      );
    case "atari":
      return (
        <>
          <rect
            x="13"
            y="28"
            width="22"
            height="12"
            rx="3"
            stroke="currentColor"
            strokeWidth="2.3"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <path d="M24 28V11" stroke="currentColor" strokeWidth="3.2" strokeLinecap="round" />
          <circle cx="17" cy="34" r="2" fill="currentColor" />
        </>
      );
    case "computer":
      return (
        <>
          <rect
            x="7"
            y="9"
            width="34"
            height="22"
            rx="3"
            stroke="currentColor"
            strokeWidth="2.2"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <path
            d="M4 37h40l-3-6H7l-3 6Z"
            stroke="currentColor"
            strokeWidth="2"
            fill="currentColor"
            fillOpacity="0.15"
          />
        </>
      );
    default:
      return (
        <>
          <rect
            x="10"
            y="9"
            width="28"
            height="30"
            rx="3"
            stroke="currentColor"
            strokeWidth="2.3"
            fill="currentColor"
            fillOpacity="0.1"
          />
          <rect
            x="15"
            y="14"
            width="18"
            height="14"
            rx="1.5"
            stroke="currentColor"
            strokeWidth="1.8"
            fill="currentColor"
            fillOpacity="0.18"
          />
          <path d="M16 34h16" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
        </>
      );
  }
}
