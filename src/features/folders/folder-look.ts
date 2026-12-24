import {
  BookOpen, Bookmark, BriefcaseBusiness, CalendarDays, Clock, Code, Coffee, Flag, FlaskConical, Folder,
  GraduationCap, Handshake, Heart, House, Lightbulb, type LucideIcon, Megaphone, MessageCircle, Palette, Plane,
  Rocket, Star, Target, UsersRound, Video,
} from "lucide-react";
import type { FolderColor, FolderIcon } from "@/types";

interface Look<Id> {
  id: Id;
  label: string;
}

/** The pictures a folder can have, in the order they are offered. */
export const FOLDER_ICONS: (Look<FolderIcon> & { icon: LucideIcon })[] = [
  { id: "folder", label: "Folder", icon: Folder },
  { id: "star", label: "Star", icon: Star },
  { id: "heart", label: "Heart", icon: Heart },
  { id: "flag", label: "Flag", icon: Flag },
  { id: "bookmark", label: "Bookmark", icon: Bookmark },
  { id: "briefcase", label: "Briefcase", icon: BriefcaseBusiness },
  { id: "users", label: "People", icon: UsersRound },
  { id: "handshake", label: "Handshake", icon: Handshake },
  { id: "message", label: "Message", icon: MessageCircle },
  { id: "video", label: "Video", icon: Video },
  { id: "calendar", label: "Calendar", icon: CalendarDays },
  { id: "clock", label: "Clock", icon: Clock },
  { id: "target", label: "Target", icon: Target },
  { id: "lightbulb", label: "Light bulb", icon: Lightbulb },
  { id: "rocket", label: "Rocket", icon: Rocket },
  { id: "code", label: "Code", icon: Code },
  { id: "palette", label: "Palette", icon: Palette },
  { id: "megaphone", label: "Megaphone", icon: Megaphone },
  { id: "graduation", label: "Graduation cap", icon: GraduationCap },
  { id: "book", label: "Book", icon: BookOpen },
  { id: "flask", label: "Flask", icon: FlaskConical },
  { id: "coffee", label: "Coffee", icon: Coffee },
  { id: "house", label: "House", icon: House },
  { id: "plane", label: "Plane", icon: Plane },
];

export const FOLDER_COLORS: (Look<FolderColor> & { text: string; fill: string })[] = [
  { id: "gray", label: "Gray", text: "text-folder-gray", fill: "bg-folder-gray" },
  { id: "purple", label: "Purple", text: "text-folder-purple", fill: "bg-folder-purple" },
  { id: "blue", label: "Blue", text: "text-folder-blue", fill: "bg-folder-blue" },
  { id: "teal", label: "Teal", text: "text-folder-teal", fill: "bg-folder-teal" },
  { id: "green", label: "Green", text: "text-folder-green", fill: "bg-folder-green" },
  { id: "yellow", label: "Yellow", text: "text-folder-yellow", fill: "bg-folder-yellow" },
  { id: "orange", label: "Orange", text: "text-folder-orange", fill: "bg-folder-orange" },
  { id: "red", label: "Red", text: "text-folder-red", fill: "bg-folder-red" },
  { id: "pink", label: "Pink", text: "text-folder-pink", fill: "bg-folder-pink" },
];
