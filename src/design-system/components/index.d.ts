import * as React from 'react';
/** Lucide glyph via the lucide-static icon font. */
export interface IconProps extends React.HTMLAttributes<HTMLElement> {
  /** Lucide icon name, kebab-case (e.g. "book-open", "library", "search"). */
  name: string;
  /** px. Default 20. */
  size?: number;
  color?: string;
}
export declare function Icon(props: IconProps): JSX.Element;
/**
 * Chunky comic-panel button with hard offset shadow. Bangers, uppercase.
 * @startingPoint section="Actions" subtitle="Primary/secondary/outline buttons" viewport="700x260"
 */
export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'outline' | 'ink' | 'ghost';
  size?: 'sm' | 'md' | 'lg';
  /** Lucide icon name before the label. */
  icon?: string;
  /** Lucide icon name after the label. */
  iconRight?: string;
  fullWidth?: boolean;
  disabled?: boolean;
  children?: React.ReactNode;
}
export declare function Button(props: ButtonProps): JSX.Element;
/** Square icon-only button. Always pass a label for a11y/tooltip. */
export interface IconButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  /** Lucide icon name. */
  icon: string;
  /** Accessible label (also used as title). */
  label: string;
  variant?: 'primary' | 'secondary' | 'outline' | 'ink' | 'ghost';
  size?: 'sm' | 'md' | 'lg';
  /** Toggled-on state (renders yellow). */
  active?: boolean;
  disabled?: boolean;
}
export declare function IconButton(props: IconButtonProps): JSX.Element;
/** Status label. rect = small uppercase chip; burst = starburst "NEW!" sticker. */
export interface BadgeProps {
  tone?: 'red' | 'yellow' | 'cyan' | 'ink' | 'paper' | 'green';
  shape?: 'rect' | 'burst';
  /** burst diameter in px. Default 56. */
  size?: number;
  children?: React.ReactNode;
  style?: React.CSSProperties;
}
export declare function Badge(props: BadgeProps): JSX.Element;
/**
 * Comic cover tile — the core library unit. Shows art (or a halftone placeholder), issue no., status and reading progress.
 * @startingPoint section="Library" subtitle="Cover tile with progress & status" viewport="700x380"
 */
export interface ComicCoverProps {
  title: string;
  issue?: number | string;
  /** Meta line under the title (publisher · year). */
  subtitle?: string;
  /** Cover image URL. Without it a colored halftone placeholder is drawn. */
  src?: string;
  /** Placeholder background color. */
  color?: string;
  /** 0–1 reading progress, drawn as a yellow strip along the bottom. */
  progress?: number;
  status?: 'new' | 'reading' | 'read';
  /** px. Default 160. Cover is always 2:3. */
  width?: number;
  /** Hide the title/subtitle caption under the cover (thumbnail use). */
  hideCaption?: boolean;
  onClick?: () => void;
  style?: React.CSSProperties;
}
export declare function ComicCover(props: ComicCoverProps): JSX.Element;
/** Reading / scan progress bar with diagonal hatch fill. */
export interface ProgressBarProps {
  value: number;
  max?: number;
  tone?: 'yellow' | 'red' | 'cyan' | 'green';
  size?: 'sm' | 'md' | 'lg';
  /** Shows label + percent above the bar. */
  label?: string;
  style?: React.CSSProperties;
}
export declare function ProgressBar(props: ProgressBarProps): JSX.Element;
/** Comic lettering container: speech bubble, thought bubble, or yellow narration caption. */
export interface SpeechBubbleProps {
  variant?: 'speech' | 'thought' | 'caption';
  /** Tail position (ignored for caption). */
  tail?: 'left' | 'right' | 'none';
  children?: React.ReactNode;
  style?: React.CSSProperties;
}
export declare function SpeechBubble(props: SpeechBubbleProps): JSX.Element;
/** Pill chip for genres, creators, filters. selected = inverted ink. */
export interface TagProps {
  selected?: boolean;
  onClick?: () => void;
  /** Shows an x button. */
  onRemove?: () => void;
  icon?: string;
  children?: React.ReactNode;
  style?: React.CSSProperties;
}
export declare function Tag(props: TagProps): JSX.Element;
/**
 * Modal panel with yellow title strip and heavy offset shadow.
 * @startingPoint section="Feedback" subtitle="Confirm / form modal" viewport="700x320"
 */
export interface DialogProps {
  open?: boolean;
  title: string;
  children?: React.ReactNode;
  /** Buttons, right-aligned in the footer. */
  actions?: React.ReactNode;
  onClose?: () => void;
  /** px. Default 480. */
  width?: number;
  /** Render without the fixed overlay (for docs/cards). */
  inline?: boolean;
  style?: React.CSSProperties;
}
export declare function Dialog(props: DialogProps): JSX.Element;
/** Transient notification panel with a colored icon block. */
export interface ToastProps {
  tone?: 'success' | 'info' | 'warning' | 'danger';
  /** Short Bangers headline (e.g. "Scan complete!"). */
  title?: string;
  message?: React.ReactNode;
  onClose?: () => void;
  style?: React.CSSProperties;
}
export declare function Toast(props: ToastProps): JSX.Element;
/** Ink tooltip with comic lettering, shown on hover. */
export interface TooltipProps {
  label: React.ReactNode;
  placement?: 'top' | 'bottom';
  /** Force open (controlled). */
  open?: boolean;
  children: React.ReactNode;
  style?: React.CSSProperties;
}
export declare function Tooltip(props: TooltipProps): JSX.Element;
/** Square ink checkbox; checked fills yellow. */
export interface CheckboxProps {
  checked?: boolean;
  onChange?: (checked: boolean) => void;
  label?: React.ReactNode;
  disabled?: boolean;
  style?: React.CSSProperties;
}
export declare function Checkbox(props: CheckboxProps): JSX.Element;
/** Text field with ink border; focus tints yellow and adds a 2px pop shadow. */
export interface InputProps extends Omit<React.InputHTMLAttributes<HTMLInputElement>, 'size'> {
  label?: string;
  hint?: string;
  /** Error message — turns border red. */
  error?: string;
  /** Leading Lucide icon. */
  icon?: string;
  size?: 'sm' | 'md';
  inputStyle?: React.CSSProperties;
}
export declare function Input(props: InputProps): JSX.Element;
/** Native select restyled with ink border + chevron. */
export interface SelectProps extends Omit<React.SelectHTMLAttributes<HTMLSelectElement>, 'size'> {
  label?: string;
  options: Array<string | { value: string; label: string }>;
  size?: 'sm' | 'md';
}
export declare function Select(props: SelectProps): JSX.Element;
/** On/off toggle; on = red track. */
export interface SwitchProps {
  checked?: boolean;
  onChange?: (checked: boolean) => void;
  label?: React.ReactNode;
  disabled?: boolean;
  style?: React.CSSProperties;
}
export declare function Switch(props: SwitchProps): JSX.Element;
/** Folder-tab (longbox divider) tabs, or a compact segmented "pills" control. */
export interface TabsProps {
  items: Array<{ id: string; label: string; count?: number }>;
  value: string;
  onChange?: (id: string) => void;
  variant?: 'folder' | 'pills';
  style?: React.CSSProperties;
}
export declare function Tabs(props: TabsProps): JSX.Element;
declare global { interface Window { ComiDexDesignSystem_31e905: { Icon: typeof Icon; Button: typeof Button; IconButton: typeof IconButton; Badge: typeof Badge; ComicCover: typeof ComicCover; ProgressBar: typeof ProgressBar; SpeechBubble: typeof SpeechBubble; Tag: typeof Tag; Dialog: typeof Dialog; Toast: typeof Toast; Tooltip: typeof Tooltip; Checkbox: typeof Checkbox; Input: typeof Input; Select: typeof Select; Switch: typeof Switch; Tabs: typeof Tabs } } }
