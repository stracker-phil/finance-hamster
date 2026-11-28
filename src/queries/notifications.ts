import { useQuery } from "@tanstack/react-query";
import { api } from "../api";

export const NOTIFICATIONS_KEY = ["notifications"] as const;

export const useNotificationPermission = () => useQuery({ queryKey: NOTIFICATIONS_KEY, queryFn: api.notificationPermission });
