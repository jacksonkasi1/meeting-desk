import { useAccess } from "@/hooks/use-access";

/** Whether the sound of the Mac may be recorded, kept up to date while `active`. */
export const useComputerPermission = (active: boolean) => useAccess("computer", active);
