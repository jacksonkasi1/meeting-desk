import type { ReactNode } from "react";
import { Row } from "@/components/ui/rows";

interface VoiceRowProps {
  /** Names the buttons of this row. */
  nameId: string;
  icon: ReactNode;
  name: string;
  badge?: ReactNode;
  description: ReactNode;
  children: ReactNode;
}

/** One of those who can turn speech into words. */
export function VoiceRow({ nameId, icon, name, badge, description, children }: VoiceRowProps) {
  return (
    <Row
      title={
        <span className="flex items-center gap-2">
          {icon}
          <span id={nameId}>{name}</span>
          {badge}
        </span>
      }
      description={description}
    >
      {children}
    </Row>
  );
}
