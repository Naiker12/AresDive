// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
import { useState } from "react";
import { MotionConfig } from "motion/react";
import type { PlatformId } from "@/data/landing-content";
import { LiquidGlassDefs } from "@/components/liquid-glass-defs";
import { Navbar } from "@/components/navbar";
import { HeroSection } from "@/components/hero-section";
import { TrustStrip } from "@/components/trust-strip";
import { ProvidersShowcase } from "@/components/providers-showcase";
import { RealAppShowcase } from "@/components/real-app-showcase";
import { HowItWorks } from "@/components/how-it-works";
import { GesturesSection } from "@/components/gestures-section";
import { CompanionStage } from "@/components/companion-stage";
import { UseCases } from "@/components/use-cases";
import { StoriesCarousel } from "@/components/stories-carousel";
import { CompareSection } from "@/components/compare-section";
import { OpenSourceSection } from "@/components/open-source";
import { FaqSection } from "@/components/faq-section";
import { InstallSection } from "@/components/install-section";
import { Footer } from "@/components/footer";

export function App() {
  const [selectedPlatform, setSelectedPlatform] = useState<PlatformId>("windows");

  return (
    <MotionConfig reducedMotion="user">
      <div className="min-h-screen bg-[var(--bg)] text-[var(--ink)]">
        <LiquidGlassDefs />
        <Navbar />
        <main>
          <HeroSection onSelectPlatform={setSelectedPlatform} />
          <TrustStrip />
          <RealAppShowcase />
          <ProvidersShowcase />
          <HowItWorks />
          <GesturesSection />
          <CompanionStage />
          <UseCases />
          <StoriesCarousel />
          <CompareSection />
          <OpenSourceSection />
          <FaqSection />
          <InstallSection
            selectedPlatform={selectedPlatform}
            onSelectPlatform={setSelectedPlatform}
          />
        </main>
        <Footer onSelectPlatform={setSelectedPlatform} />
      </div>
    </MotionConfig>
  );
}

export default App;
