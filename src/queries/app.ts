import { useQuery } from "@tanstack/react-query";
import { api } from "../api";

export const APP_INFO_KEY = ["app-info"] as const;
export const BACKUP_INCLUDED_KEY = ["backup-included"] as const;

export const useAppInfo = () => useQuery({ queryKey: APP_INFO_KEY, queryFn: api.appInfo });

/** Whether Time Machine backs up the data folder; read again each time a window opens, as it changes outside. */
export const useBackupIncluded = () => useQuery({ queryKey: BACKUP_INCLUDED_KEY, queryFn: api.backupIncluded });
