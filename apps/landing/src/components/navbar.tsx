// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useEffect, useState } from "react";
import { motion, useScroll, useSpring } from "motion/react";
import { Menu, X } from "lucide-react";
import { GithubIcon, WindowsIcon } from "@/components/icons";
import logo from "@/assets/brand/aresdive-logo.svg";
import { NAV_LINKS, REPO_URL } from "@/data/landing-content";

export function Navbar() {
  const [scrolled, setScrolled] = useState(false);
  const [open, setOpen] = useState(false);
  const { scrollYProgress } = useScroll();
  const progressX = useSpring(scrollYProgress, {
    stiffness: 260,
    damping: 32,
    restDelta: 0.001,
  });

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 10);
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  useEffect(() => {
    document.body.style.overflow = open ? "hidden" : "";
    return () => {
      document.body.style.overflow = "";
    };
  }, [open]);

  return (
    <>
      <header className={`nav-sticky ${scrolled ? "is-scrolled" : ""}`}>
        <motion.div
          className="nav-progress"
          style={{ scaleX: progressX }}
          aria-hidden="true"
        />
        <div className="nav-inner">
          <a href="#top" className="nav-brand" aria-label="AresDive inicio">
            <img src={logo} alt="AresDive" className="nav-brand-img" />
          </a>

          <nav className="nav-links" aria-label="Navegación principal">
            {NAV_LINKS.map((link) => (
              <a key={link.href} href={link.href} className="nav-link">
                {link.label}
              </a>
            ))}
          </nav>

          <div className="nav-actions">
            <a
              href={REPO_URL}
              target="_blank"
              rel="noreferrer"
              className="pill-btn pill-btn--line"
            >
              <GithubIcon className="size-4" />
              GitHub
            </a>
            <a href="#install" className="pill-btn pill-btn--primary">
              <WindowsIcon className="size-3.5" />
              Para Windows
            </a>
          </div>

          <button
            type="button"
            className="nav-mobile-btn"
            aria-expanded={open}
            aria-controls="mobile-menu"
            onClick={() => setOpen((v) => !v)}
          >
            {open ? <X className="size-4" /> : <Menu className="size-4" />}
            Menú
          </button>
        </div>
      </header>

      {open && (
        <div id="mobile-menu" className="mobile-drawer" role="dialog" aria-modal="true">
          <div className="flex items-center justify-between pb-6 border-b border-[var(--line)]">
            <img src={logo} alt="AresDive" className="nav-brand-img" />
            <button
              type="button"
              className="nav-mobile-btn"
              style={{ display: "inline-flex" }}
              onClick={() => setOpen(false)}
              aria-label="Cerrar menú"
            >
              <X className="size-4" />
            </button>
          </div>
          <nav className="flex flex-col gap-2 py-8" aria-label="Navegación móvil">
            {NAV_LINKS.map((link) => (
              <a
                key={link.href}
                href={link.href}
                onClick={() => setOpen(false)}
                className="py-3 text-xl font-medium tracking-tight text-[var(--ink)] border-b border-[var(--line)]"
              >
                {link.label}
              </a>
            ))}
          </nav>
          <div className="mt-auto flex flex-col gap-3">
            <a
              href="#install"
              onClick={() => setOpen(false)}
              className="pill-btn pill-btn--primary pill-btn--lg w-full"
            >
              <WindowsIcon className="size-4" />
              Descargar / Ejecutar en Windows
            </a>
            <a
              href={REPO_URL}
              target="_blank"
              rel="noreferrer"
              className="pill-btn pill-btn--line pill-btn--lg w-full"
            >
              <GithubIcon className="size-4" />
              Ver repositorio en GitHub
            </a>
          </div>
        </div>
      )}
    </>
  );
}
