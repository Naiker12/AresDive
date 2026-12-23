// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
export function GithubIcon({ className = "size-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.53 1.032 1.53 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0 1 12 6.844a9.59 9.59 0 0 1 2.504.337c1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.02 10.02 0 0 0 22 12.017C22 6.484 17.522 2 12 2Z" />
    </svg>
  );
}

export function WindowsIcon({ className = "size-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M3 4.5a1 1 0 0 1 1-1h7v7.5H3V4.5Zm9.5-1H20a1 1 0 0 1 1 1V11h-8.5V3.5ZM3 12.5h8V20H4a1 1 0 0 1-1-1v-6.5Zm9.5 0H21V19a1 1 0 0 1-1 1h-7.5v-7.5Z" />
    </svg>
  );
}

export function AppleIcon({ className = "size-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M16.36 12.83c-.02-2.16 1.77-3.2 1.85-3.25-1.01-1.48-2.58-1.68-3.14-1.7-1.32-.14-2.6.79-3.28.79-.68 0-1.72-.77-2.83-.75-1.44.02-2.78.85-3.52 2.15-1.52 2.63-.39 6.52 1.08 8.65.72 1.04 1.57 2.2 2.69 2.16 1.09-.04 1.5-.7 2.81-.7 1.31 0 1.68.7 2.83.68 1.17-.02 1.91-1.05 2.62-2.1.84-1.22 1.18-2.41 1.2-2.47-.03-.01-2.29-.88-2.31-3.26ZM14.2 6.52c.59-.72.99-1.72.88-2.72-.85.03-1.9.57-2.51 1.28-.55.64-1.03 1.66-.9 2.64.96.07 1.94-.48 2.53-1.2Z" />
    </svg>
  );
}

export function LinuxIcon({ className = "size-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={className}>
      <path d="M12 2.8c-2.2 0-3.6 1.7-3.6 4.1 0 1.5-.3 2.5-1.2 4-1 1.6-1.9 3.2-1.7 5 .2 2 1.7 3.4 3.6 3.7" />
      <path d="M12 2.8c2.2 0 3.6 1.7 3.6 4.1 0 1.5.3 2.5 1.2 4 1 1.6 1.9 3.2 1.7 5-.2 2-1.7 3.4-3.6 3.7" />
      <ellipse cx="12" cy="14.2" rx="3.4" ry="4.4" fill="currentColor" fillOpacity="0.14" />
      <path d="m10.4 8.2 1.6 1 1.6-1" />
      <circle cx="10.4" cy="6.1" r="0.6" fill="currentColor" stroke="none" />
      <circle cx="13.6" cy="6.1" r="0.6" fill="currentColor" stroke="none" />
      <path d="M7.2 20.1c1-.7 2.4-.7 3.4 0M13.4 20.1c1-.7 2.4-.7 3.4 0" />
    </svg>
  );
}

export function AndroidIcon({ className = "size-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M17.5 9.1 19 6.5a.5.5 0 0 0-.87-.5l-1.55 2.7a9.2 9.2 0 0 0-9.16 0L5.87 6a.5.5 0 0 0-.87.5l1.5 2.6A7.6 7.6 0 0 0 3.5 15.2h17a7.6 7.6 0 0 0-3-6.1ZM8.6 12.9a.9.9 0 1 1 0-1.8.9.9 0 0 1 0 1.8Zm6.8 0a.9.9 0 1 1 0-1.8.9.9 0 0 1 0 1.8Z" />
      <rect x="4" y="16.4" width="16" height="2.4" rx="1.2" opacity="0.55" />
    </svg>
  );
}

/* Monochrome Brand Marks for Trust Strip */
export function OpenAIIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M22.282 9.821a5.985 5.985 0 0 0-.516-4.91 6.046 6.046 0 0 0-6.51-2.9A6.065 6.065 0 0 0 4.981 4.18a5.985 5.985 0 0 0-3.998 2.9 6.046 6.046 0 0 0 .743 7.097 5.98 5.98 0 0 0 .51 4.911 6.051 6.051 0 0 0 6.515 2.9A5.985 5.985 0 0 0 13.26 24a6.056 6.056 0 0 0 5.772-4.206 5.99 5.99 0 0 0 3.997-2.9 6.056 6.056 0 0 0-.747-7.073ZM13.26 22.43a4.476 4.476 0 0 1-2.876-1.04l.141-.081 4.779-2.758a.795.795 0 0 0 .392-.681v-6.737l2.02 1.168a.071.071 0 0 1 .038.052v5.583a4.504 4.504 0 0 1-4.494 4.493ZM3.6 18.304a4.47 4.47 0 0 1-.535-3.014l.142.085 4.783 2.759a.771.771 0 0 0 .78 0l5.843-3.369v2.332a.08.08 0 0 1-.033.062L9.74 19.95a4.5 4.5 0 0 1-6.14-1.646ZM2.34 7.896a4.485 4.485 0 0 1 2.366-1.973V11.6a.766.766 0 0 0 .388.676l5.815 3.355-2.02 1.168a.076.076 0 0 1-.071 0l-4.83-2.786A4.504 4.504 0 0 1 2.34 7.896Zm16.597 3.855-5.833-3.387L15.119 7.2a.076.076 0 0 1 .071 0l4.83 2.791a4.494 4.494 0 0 1-.676 8.105v-5.678a.79.79 0 0 0-.407-.667Zm2.01-3.023-.141-.085-4.774-2.782a.776.776 0 0 0-.785 0L9.409 9.23V6.897a.066.066 0 0 1 .028-.061l4.83-2.787a4.5 4.5 0 0 1 6.68 4.66ZM8.306 12.863l-2.02-1.164a.08.08 0 0 1-.038-.057V6.074a4.5 4.5 0 0 1 7.375-3.453l-.142.08L8.704 5.46a.795.795 0 0 0-.393.681Zm1.097-2.365 2.602-1.5 2.607 1.5v2.999l-2.597 1.5-2.607-1.5Z" />
    </svg>
  );
}

export function AnthropicIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M13.827 3.52h3.603L24 20h-3.603l-6.57-16.48Zm-7.258 0h3.767L16.906 20h-3.674l-1.343-3.461H5.017L3.674 20H0l6.57-16.48Zm4.132 9.959-2.25-5.795-2.25 5.795h4.5Z" />
    </svg>
  );
}

export function GeminiIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M12 1.5c.3 5.5 4.9 10.1 10.5 10.5-5.6.4-10.2 5-10.5 10.5-.3-5.5-4.9-10.1-10.5-10.5C7.1 11.6 11.7 7 12 1.5Z" />
    </svg>
  );
}

export function GroqIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M12 3a6.5 6.5 0 0 0-6.5 6.5c0 3.04 2.1 5.6 4.93 6.32v-2.66a3.9 3.9 0 1 1 5.47-3.66V15a6 6 0 0 1-6 6v-2.5a3.5 3.5 0 0 0 3.5-3.5v-.44A6.5 6.5 0 0 0 12 3Z" />
    </svg>
  );
}

export function OpenRouterIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={className}>
      <circle cx="6" cy="12" r="2.2" fill="currentColor" stroke="none" />
      <circle cx="18" cy="6.5" r="2.2" fill="currentColor" stroke="none" />
      <circle cx="18" cy="17.5" r="2.2" fill="currentColor" stroke="none" />
      <path d="M8.2 12h2.8l4.9-4.7M11 12l4.9 4.7" />
    </svg>
  );
}

export function OllamaIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className={className}>
      <path d="M8.5 9V5.2a1.2 1.2 0 0 1 2.2-.6L12 7l1.3-2.4a1.2 1.2 0 0 1 2.2.6V9" />
      <rect x="6" y="9" width="12" height="10.5" rx="5.2" />
      <circle cx="9.8" cy="13.8" r="1" fill="currentColor" stroke="none" />
      <circle cx="14.2" cy="13.8" r="1" fill="currentColor" stroke="none" />
      <path d="M10.7 16.4h2.6" />
    </svg>
  );
}

export function WhisperIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <rect x="3" y="10" width="2.4" height="4" rx="1.2" />
      <rect x="7" y="6.5" width="2.4" height="11" rx="1.2" />
      <rect x="11" y="3.5" width="2.4" height="17" rx="1.2" />
      <rect x="15" y="7" width="2.4" height="10" rx="1.2" />
      <rect x="19" y="9.5" width="2.4" height="5" rx="1.2" />
    </svg>
  );
}

/* Bespoke crisp UI icons for cards & feature callouts */
export function ShieldGateIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
      <path
        d="M12 2.8 4.6 5.9v5.6c0 4.8 3.2 8.9 7.4 9.9 4.2-1 7.4-5.1 7.4-9.9V5.9L12 2.8Z"
        fill="currentColor"
        fillOpacity="0.14"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinejoin="round"
      />
      <path
        d="m8.9 12.1 2.1 2.1 4.2-4.4"
        stroke="currentColor"
        strokeWidth="1.9"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function VoiceWaveIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
      <rect x="2.5" y="2.5" width="19" height="19" rx="6" fill="currentColor" fillOpacity="0.12" />
      <path
        d="M7 10.5v3M10.2 7.5v9M13.5 9.2v5.6M16.8 6.8v10.4"
        stroke="currentColor"
        strokeWidth="1.9"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function TargetWindowIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
      <rect
        x="3"
        y="4.2"
        width="18"
        height="15.6"
        rx="3.2"
        fill="currentColor"
        fillOpacity="0.1"
        stroke="currentColor"
        strokeWidth="1.7"
      />
      <path d="M3 8.8h18" stroke="currentColor" strokeWidth="1.6" />
      <circle cx="6.5" cy="6.5" r="0.9" fill="currentColor" />
      <circle cx="9.2" cy="6.5" r="0.9" fill="currentColor" />
      <path
        d="m10.5 12.2 2.2 4.9 1-2 2.1-.8-5.3-2.1Z"
        fill="currentColor"
      />
    </svg>
  );
}

export function KeyVaultIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
      <circle
        cx="9"
        cy="12"
        r="4.2"
        fill="currentColor"
        fillOpacity="0.14"
        stroke="currentColor"
        strokeWidth="1.75"
      />
      <path
        d="M13.2 12H21M18 12v3M15.4 12v2.2"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
      />
      <circle cx="8.6" cy="12" r="1.2" fill="currentColor" />
    </svg>
  );
}

export function CpuLocalIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
      <rect
        x="6.2"
        y="6.2"
        width="11.6"
        height="11.6"
        rx="2.6"
        fill="currentColor"
        fillOpacity="0.14"
        stroke="currentColor"
        strokeWidth="1.7"
      />
      <rect x="9.8" y="9.8" width="4.4" height="4.4" rx="1" fill="currentColor" />
      <path
        d="M9.5 3.4v2.6M14.5 3.4v2.6M9.5 18v2.6M14.5 18v2.6M3.4 9.5H6M3.4 14.5H6M18 9.5h2.6M18 14.5h2.6"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function CodeStackIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
      <path
        d="m12 3.2 8.4 4.5L12 12.2 3.6 7.7 12 3.2Z"
        fill="currentColor"
        fillOpacity="0.16"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinejoin="round"
      />
      <path
        d="m3.6 12.2 8.4 4.5 8.4-4.5M3.6 16.5 12 21l8.4-4.5"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function ThreatDocIcon({ className = "size-5" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
      <path
        d="M7 3.5h7.2l4.3 4.3V19a1.8 1.8 0 0 1-1.8 1.8H7A1.8 1.8 0 0 1 5.2 19V5.3A1.8 1.8 0 0 1 7 3.5Z"
        fill="currentColor"
        fillOpacity="0.12"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinejoin="round"
      />
      <path
        d="M14 3.6V8h4.4M8.8 12.5h6.4M8.8 16h4.2"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinecap="round"
      />
    </svg>
  );
}
