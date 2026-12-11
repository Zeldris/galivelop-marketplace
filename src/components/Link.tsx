import type { ReactNode } from 'react';
import { useLanguage } from '../i18n/Language';
import { isPlainClick, routeAddress, type Route } from '../routing';

export type Navigate = (route: Route) => void;

/** A real link to a page of the site; a plain click moves there without reloading. */
export function Link({
  to,
  navigate,
  children,
  ...rest
}: {
  to: Route;
  navigate: Navigate;
  className?: string;
  'aria-label'?: string;
  children: ReactNode;
}) {
  const { language } = useLanguage();
  return (
    <a
      {...rest}
      href={routeAddress(language, to)}
      onClick={(e) => {
        if (!isPlainClick(e)) return;
        e.preventDefault();
        navigate(to);
      }}
    >
      {children}
    </a>
  );
}
