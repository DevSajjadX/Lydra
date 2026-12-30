// Every icon in the app comes from Lucide through this file. Never draw one by hand: a hand-made gear twice read as a light/dark switch.
import {
  Ban, ArrowRight, Bell, Calendar1, CalendarDays, CalendarRange, Check, CheckCheck, ChevronDown, ChevronLeft, ChevronRight, ChevronsUp, CircleAlert, CircleArrowUp, CircleCheck, CircleDashed, CirclePause, CirclePlay, CircleStop, CircleX, ClipboardCheck, Clock, Ellipsis, Equal,
  EyeOff, FileText, FolderSearch, Gauge, GripVertical, HardDrive, Info, Layers, Lightbulb, Lock, Monitor, NotebookPen, PanelLeft, Pencil, Plus, Power, RefreshCw, Search, Send, Settings, ShieldCheck, SquareTerminal, Trash2, TriangleAlert, Undo2, UsersRound, X, type LucideIcon,
} from "lucide-react";

/** One line weight for every size: Lucide draws on a 24 grid, and the shown stroke is 1.5 px. They take the text color. */
const icon = (Icon: LucideIcon, size = 16, className?: string) => () =>
  <Icon size={size} strokeWidth={(1.5 * 24) / size} className={className} aria-hidden="true" />;

export const PlusIcon = icon(Plus);
export const GearIcon = icon(Settings);
export const BackIcon = icon(ChevronLeft);
export const SyncIcon = icon(RefreshCw, 14);
export const WarnIcon = icon(TriangleAlert, 14, "warn-icon");
export const CheckIcon = icon(Check);
export const CheckAllIcon = icon(CheckCheck);
export const XIcon = icon(X, 12);
export const TrashIcon = icon(Trash2);
export const NoteIcon = icon(Info, 14);
export const MoreIcon = icon(Ellipsis);
export const GripIcon = icon(GripVertical);
export const ChevronDownIcon = icon(ChevronDown);
export const ChevronRightIcon = icon(ChevronRight, 14);
export const ArrowRightIcon = icon(ArrowRight, 14);
export const CircleXIcon = icon(CircleX);
export const CircleCheckIcon = icon(CircleCheck);
export const TriangleAlertIcon = icon(TriangleAlert);
export const BellIcon = icon(Bell);
export const SidebarIcon = icon(PanelLeft);
export const UpdateIcon = icon(CircleArrowUp);

// The text theme (Marks.tsx): 13 px beside small text.
export const HighIcon = icon(ChevronsUp, 14);
export const MediumIcon = icon(Equal, 14);
export const LowIcon = icon(ChevronDown, 14);
export const DayIcon = icon(Calendar1, 13);
export const WeekIcon = icon(CalendarRange, 13);
export const CalendarIcon = icon(CalendarDays, 13);
export const NotesIcon = icon(NotebookPen, 13);
export const CheckupIcon = icon(FolderSearch, 13);
export const FileIcon = icon(FileText, 13);
export const OkIcon = icon(CircleCheck, 14);
export const FailedIcon = icon(CircleX, 14);
export const DismissedIcon = icon(Ban, 14);
export const EditedIcon = icon(Pencil, 13);
export const UndoneIcon = icon(Undo2, 14);
export const PausedIcon = icon(CirclePause, 14);
export const RunningIcon = icon(CirclePlay, 14);
export const StoppedIcon = icon(CircleStop, 14);
export const NotRunIcon = icon(CircleDashed, 14);
export const ClockIcon = icon(Clock, 13);
export const CapIcon = icon(Gauge, 13);
export const LimitsIcon = icon(Layers, 13);
// About Retro.
export const ReadsIcon = icon(Search);
export const FindsIcon = icon(Lightbulb);
export const PrivateIcon = icon(Lock);
export const NeverIcon = icon(ShieldCheck);
export const StoredIcon = icon(HardDrive);
export const LimitIcon = icon(Layers);
export const PowerIcon = icon(Power);
export const MissIcon = icon(EyeOff);
export const CostIcon = icon(Gauge);

// Places in the sidebar.
export const AccountsIcon = icon(UsersRound);
export const NeedsYouIcon = icon(CircleAlert);
export const AsksIcon = icon(CircleAlert, 14);
export const OnIcon = icon(Power, 14);
export const JobsIcon = icon(Clock);
export const SessionsIcon = icon(SquareTerminal);
export const ChannelsIcon = icon(Send);
export const MachinesIcon = icon(Monitor);
export const ReviewIcon = icon(ClipboardCheck);
