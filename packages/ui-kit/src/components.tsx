import type { InputHTMLAttributes, MouseEventHandler, ReactNode } from "react";
import {
  Button as HeroButton,
  Card as HeroCard,
  Chip as HeroChip,
  Input as HeroInput,
} from "@heroui/react";

export * from "@heroui/react";

export const BRAND_COLORS = {
  primary: "#3359FD",
  primaryHover: "#2748D8",
  accent: "#22E8B5",
} as const;

export interface ButtonProps {
  children?: ReactNode;
  variant?: "primary" | "secondary" | "danger" | "ghost";
  size?: "sm" | "md";
  type?: "button" | "submit" | "reset";
  disabled?: boolean;
  isDisabled?: boolean;
  title?: string;
  className?: string;
  onClick?: MouseEventHandler<HTMLButtonElement>;
}

export function Button({
  variant = "secondary",
  size = "md",
  type = "button",
  disabled,
  isDisabled,
  title,
  className = "",
  onClick,
  children,
}: ButtonProps) {
  const heroVariant =
    variant === "primary"
      ? "primary"
      : variant === "danger"
        ? "danger"
        : variant === "ghost"
          ? "ghost"
          : "secondary";

  return (
    <HeroButton
      type={type}
      variant={heroVariant}
      size={size}
      isDisabled={isDisabled ?? disabled}
      aria-label={title}
      className={className}
      onPress={() => {
        if (onClick) {
          onClick({} as React.MouseEvent<HTMLButtonElement>);
        }
      }}
    >
      {children}
    </HeroButton>
  );
}

export function Card({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return <HeroCard className={className}>{children}</HeroCard>;
}

export function Badge({
  children,
  tone = "neutral",
}: {
  children: ReactNode;
  tone?: "neutral" | "primary" | "success" | "warning" | "danger";
}) {
  const color =
    tone === "primary"
      ? "accent"
      : tone === "success"
        ? "success"
        : tone === "warning"
          ? "warning"
          : tone === "danger"
            ? "danger"
            : "default";

  return (
    <HeroChip color={color} variant="soft" size="sm">
      <HeroChip.Label>{children}</HeroChip.Label>
    </HeroChip>
  );
}

export function PageHeader({
  title,
  subtitle,
  actions,
}: {
  title: string;
  subtitle?: string;
  actions?: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-start justify-between gap-4">
      <div>
        <h1 className="text-2xl font-bold tracking-tight">{title}</h1>
        {subtitle && (
          <p className="mt-1 text-sm text-[var(--muted)]">{subtitle}</p>
        )}
      </div>
      {actions && <div className="flex items-center gap-2">{actions}</div>}
    </div>
  );
}

export function EmptyState({ message }: { message: string }) {
  return (
    <div className="p-10 text-center text-sm text-[var(--muted)]">{message}</div>
  );
}

export function Input({ className = "", ...props }: InputHTMLAttributes<HTMLInputElement>) {
  return <HeroInput className={`w-full ${className}`} {...props} />;
}
