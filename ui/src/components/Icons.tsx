import React from "react";

interface IconProps {
  size?: number;
  className?: string;
}

const baseProps = (size: number, className?: string) => ({
  width: size,
  height: size,
  viewBox: "0 0 16 16",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.4,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
  className,
  "aria-hidden": true as const
});

export const IconSidebar: React.FC<IconProps> = ({ size = 15, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="2" y="2.5" width="12" height="11" rx="2" />
    <line x1="6" y1="2.5" x2="6" y2="13.5" />
  </svg>
);

export const IconSearch: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <circle cx="7" cy="7" r="4.5" />
    <line x1="10.4" y1="10.4" x2="13.8" y2="13.8" />
  </svg>
);

export const IconSettings: React.FC<IconProps> = ({ size = 15, className }) => (
  <svg {...baseProps(size, className)}>
    <circle cx="8" cy="8" r="2.2" />
    <path d="M8 1.8v1.6M8 12.6v1.6M1.8 8h1.6M12.6 8h1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1" />
  </svg>
);

export const IconRefresh: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M13 8a5 5 0 1 1-1.4-3.5" />
    <polyline points="13 2.5 13 5.5 10 5.5" />
  </svg>
);

export const IconSync: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M2.5 8a5.5 5.5 0 0 1 9.5-3.7" />
    <polyline points="12.2 2 12.2 4.8 9.4 4.8" />
    <path d="M13.5 8a5.5 5.5 0 0 1-9.5 3.7" />
    <polyline points="3.8 14 3.8 11.2 6.6 11.2" />
  </svg>
);

export const IconFolder: React.FC<IconProps> = ({ size = 15, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h2.8l1.4 1.6h4.8A1.5 1.5 0 0 1 14 6.1v5.9a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12V4.5Z" />
  </svg>
);

export const IconDoc: React.FC<IconProps> = ({ size = 15, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M4 2h5.2L12.5 5.3V13a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1Z" />
    <polyline points="9 2 9 5.5 12.5 5.5" />
    <line x1="5.5" y1="8.2" x2="10.5" y2="8.2" />
    <line x1="5.5" y1="10.8" x2="9.2" y2="10.8" />
  </svg>
);

export const IconTable: React.FC<IconProps> = ({ size = 15, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
    <line x1="2" y1="6" x2="14" y2="6" />
    <line x1="2" y1="9.8" x2="14" y2="9.8" />
    <line x1="6.3" y1="6" x2="6.3" y2="13.5" />
  </svg>
);

export const IconCloud: React.FC<IconProps> = ({ size = 15, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M4.5 12.5h7.4a2.6 2.6 0 0 0 .5-5.1A4 4 0 0 0 4.6 6.5 2.7 2.7 0 0 0 4.5 12.5Z" />
  </svg>
);

export const IconExternal: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <path d="M10 2.5h3.5V6" />
    <line x1="7.5" y1="8.5" x2="13.5" y2="2.5" />
    <path d="M12.5 9v3.2a1.3 1.3 0 0 1-1.3 1.3H3.8a1.3 1.3 0 0 1-1.3-1.3V4.8A1.3 1.3 0 0 1 3.8 3.5H7" />
  </svg>
);

export const IconTrash: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <polyline points="2.8 4.2 13.2 4.2" />
    <path d="M5.5 4.2V2.8a.8.8 0 0 1 .8-.8h3.4a.8.8 0 0 1 .8.8v1.4" />
    <path d="M4.2 4.2l.7 9a1 1 0 0 0 1 .9h4.2a1 1 0 0 0 1-.9l.7-9" />
  </svg>
);

export const IconTerminal: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="2" y="2.5" width="12" height="11" rx="1.8" />
    <polyline points="4.8 6.2 7 8.2 4.8 10.2" />
    <line x1="8.2" y1="10.2" x2="11.2" y2="10.2" />
  </svg>
);

export const IconCopy: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="5.5" y="5.5" width="8" height="8" rx="1.4" />
    <path d="M3.5 10.5H3a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1h6.5a1 1 0 0 1 1 1v.5" />
  </svg>
);

export const IconSplit: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <rect x="2" y="2.5" width="12" height="11" rx="1.8" />
    <line x1="8.5" y1="2.5" x2="8.5" y2="13.5" />
  </svg>
);

export const IconChevronRight: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <polyline points="6 4 10 8 6 12" />
  </svg>
);

export const IconChevronDown: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg {...baseProps(size, className)}>
    <polyline points="4 6 8 10 12 6" />
  </svg>
);

export const IconCheck: React.FC<IconProps> = ({ size = 11, className }) => (
  <svg {...baseProps(size, className)} strokeWidth={2.2}>
    <polyline points="3 8.5 6.5 12 13 4.5" />
  </svg>
);

export const IconMinus: React.FC<IconProps> = ({ size = 11, className }) => (
  <svg {...baseProps(size, className)} strokeWidth={2.2}>
    <line x1="3.5" y1="8" x2="12.5" y2="8" />
  </svg>
);

export const IconTasks: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg {...baseProps(size, className)}>
    <line x1="6" y1="4.2" x2="13.5" y2="4.2" />
    <line x1="6" y1="8" x2="13.5" y2="8" />
    <line x1="6" y1="11.8" x2="13.5" y2="11.8" />
    <circle cx="3" cy="4.2" r="0.9" fill="currentColor" />
    <circle cx="3" cy="8" r="0.9" fill="currentColor" />
    <circle cx="3" cy="11.8" r="0.9" fill="currentColor" />
  </svg>
);

export const IconWinMinimize: React.FC = () => (
  <svg width="11" height="11" viewBox="0 0 11 11" fill="none" stroke="currentColor" strokeWidth="1.15">
    <line x1="1.5" y1="5.5" x2="9.5" y2="5.5" />
  </svg>
);

export const IconWinMaximize: React.FC = () => (
  <svg width="11" height="11" viewBox="0 0 11 11" fill="none" stroke="currentColor" strokeWidth="1.15">
    <rect x="1.8" y="1.8" width="7.4" height="7.4" rx="1" />
  </svg>
);

export const IconWinRestore: React.FC = () => (
  <svg width="11" height="11" viewBox="0 0 11 11" fill="none" stroke="currentColor" strokeWidth="1.15">
    <rect x="1.5" y="3.2" width="6.2" height="6.2" rx="0.9" />
    <path d="M3.3 3.2V2.1a.6.6 0 0 1 .6-.6h5a.6.6 0 0 1 .6.6v5a.6.6 0 0 1-.6.6H7.7" />
  </svg>
);

export const IconWinClose: React.FC = () => (
  <svg width="11" height="11" viewBox="0 0 11 11" fill="none" stroke="currentColor" strokeWidth="1.15">
    <line x1="2" y1="2" x2="9" y2="9" />
    <line x1="9" y1="2" x2="2" y2="9" />
  </svg>
);
