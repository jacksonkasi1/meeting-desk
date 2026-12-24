import { TriangleAlert } from "lucide-react";
import { Component, type ReactNode } from "react";
import { EmptyState } from "@/components/empty-state";
import { Button } from "@/components/ui/button";

/** A screen that fails says so. The rest of the window, and a recording, go on. */
export class ScreenGuard extends Component<{ children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  override render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div role="alert" className="@container h-full">
        <EmptyState
          icon={TriangleAlert}
          title="This page can't be shown"
          actions={<Button onClick={() => this.setState({ failed: false })}>Try again</Button>}
        >
          Your meetings are safe. If it happens again, quit Meeting Desk and open it again.
        </EmptyState>
      </div>
    );
  }
}
