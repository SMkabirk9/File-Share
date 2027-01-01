// Microsoft's Fluent icons (MIT), only the ones this program uses, under plain names.
import Ic from './Ic.svelte'
import Plus_ from '@fluentui/svg-icons/icons/add_20_regular.svg?raw'
import ArrowDownUp_ from '@fluentui/svg-icons/icons/arrow_sort_20_regular.svg?raw'
import Settings_ from '@fluentui/svg-icons/icons/settings_20_regular.svg?raw'
import FolderOpen_ from '@fluentui/svg-icons/icons/folder_open_20_regular.svg?raw'
import Smartphone_ from '@fluentui/svg-icons/icons/phone_20_regular.svg?raw'
import Printer_ from '@fluentui/svg-icons/icons/print_20_regular.svg?raw'
import X_ from '@fluentui/svg-icons/icons/dismiss_20_regular.svg?raw'
import House_ from '@fluentui/svg-icons/icons/home_20_regular.svg?raw'
import FileUp_ from '@fluentui/svg-icons/icons/document_arrow_up_20_regular.svg?raw'
import FolderUp_ from '@fluentui/svg-icons/icons/folder_arrow_up_20_regular.svg?raw'
import MessageSquareText_ from '@fluentui/svg-icons/icons/chat_20_regular.svg?raw'
import Copy_ from '@fluentui/svg-icons/icons/copy_20_regular.svg?raw'
import FolderPlus_ from '@fluentui/svg-icons/icons/folder_add_20_regular.svg?raw'
import FilePlus_ from '@fluentui/svg-icons/icons/document_add_20_regular.svg?raw'
import ArrowLeft_ from '@fluentui/svg-icons/icons/arrow_left_20_regular.svg?raw'
import Search_ from '@fluentui/svg-icons/icons/search_20_regular.svg?raw'
import LayoutGrid_ from '@fluentui/svg-icons/icons/grid_20_regular.svg?raw'
import List_ from '@fluentui/svg-icons/icons/text_bullet_list_ltr_20_regular.svg?raw'
import Download_ from '@fluentui/svg-icons/icons/arrow_download_20_regular.svg?raw'
import Upload_ from '@fluentui/svg-icons/icons/arrow_upload_20_regular.svg?raw'
import Send_ from '@fluentui/svg-icons/icons/send_20_regular.svg?raw'
import Pencil_ from '@fluentui/svg-icons/icons/edit_20_regular.svg?raw'
import Trash2_ from '@fluentui/svg-icons/icons/delete_20_regular.svg?raw'
import ChevronRight_ from '@fluentui/svg-icons/icons/chevron_right_20_regular.svg?raw'
import ChevronLeft_ from '@fluentui/svg-icons/icons/chevron_left_20_regular.svg?raw'
import Lock_ from '@fluentui/svg-icons/icons/lock_closed_20_regular.svg?raw'
import Check_ from '@fluentui/svg-icons/icons/checkmark_16_regular.svg?raw'
import RefreshCw_ from '@fluentui/svg-icons/icons/arrow_sync_20_regular.svg?raw'
import RotateCw_ from '@fluentui/svg-icons/icons/arrow_clockwise_20_regular.svg?raw'
import FolderInput_ from '@fluentui/svg-icons/icons/folder_arrow_right_20_regular.svg?raw'
import Radar_ from '@fluentui/svg-icons/icons/live_20_regular.svg?raw'
import Pause_ from '@fluentui/svg-icons/icons/pause_20_regular.svg?raw'
import Play_ from '@fluentui/svg-icons/icons/play_20_regular.svg?raw'
import ArrowDown_ from '@fluentui/svg-icons/icons/arrow_down_20_regular.svg?raw'
import ArrowUp_ from '@fluentui/svg-icons/icons/arrow_up_20_regular.svg?raw'
import File_ from '@fluentui/svg-icons/icons/document_24_regular.svg?raw'
import FileText_ from '@fluentui/svg-icons/icons/document_text_24_regular.svg?raw'
import FilePdf_ from '@fluentui/svg-icons/icons/document_pdf_24_regular.svg?raw'
import FileImage_ from '@fluentui/svg-icons/icons/image_24_regular.svg?raw'
import FileVideo_ from '@fluentui/svg-icons/icons/video_clip_24_regular.svg?raw'
import FileMusic_ from '@fluentui/svg-icons/icons/music_note_2_24_regular.svg?raw'
import FileSpreadsheet_ from '@fluentui/svg-icons/icons/document_table_24_regular.svg?raw'
import FileArchive_ from '@fluentui/svg-icons/icons/folder_zip_24_regular.svg?raw'
import AppWindow_ from '@fluentui/svg-icons/icons/app_generic_24_regular.svg?raw'
import Presentation_ from '@fluentui/svg-icons/icons/slide_layout_24_regular.svg?raw'
import HardDrive_ from '@fluentui/svg-icons/icons/hard_drive_24_regular.svg?raw'
import Usb_ from '@fluentui/svg-icons/icons/usb_stick_24_regular.svg?raw'
import Person_ from '@fluentui/svg-icons/icons/person_home_24_regular.svg?raw'
import Folder_ from '@fluentui/svg-icons/icons/folder_24_filled.svg?raw'
import History_ from '@fluentui/svg-icons/icons/history_20_regular.svg?raw'
import More_ from '@fluentui/svg-icons/icons/chevron_down_20_regular.svg?raw'
import Share_ from '@fluentui/svg-icons/icons/share_20_regular.svg?raw'
import People_ from '@fluentui/svg-icons/icons/people_20_regular.svg?raw'
import User_ from '@fluentui/svg-icons/icons/person_20_regular.svg?raw'
import Pin_ from '@fluentui/svg-icons/icons/pin_20_regular.svg?raw'
import PinOn_ from '@fluentui/svg-icons/icons/pin_20_filled.svg?raw'
import Pulse_ from '@fluentui/svg-icons/icons/pulse_20_regular.svg?raw'
import Eye_ from '@fluentui/svg-icons/icons/eye_20_regular.svg?raw'
import Clock_ from '@fluentui/svg-icons/icons/clock_20_regular.svg?raw'
import Out_ from '@fluentui/svg-icons/icons/open_20_regular.svg?raw'
import Stop_ from '@fluentui/svg-icons/icons/record_stop_20_regular.svg?raw'
import Tell_ from '@fluentui/svg-icons/icons/arrow_circle_up_20_regular.svg?raw'

const of = (svg) => (at, p) => Ic(at, { svg, get size() { return p.size }, get label() { return p['aria-label'] } })
export const Plus = of(Plus_)
export const ArrowDownUp = of(ArrowDownUp_)
export const Settings = of(Settings_)
export const FolderOpen = of(FolderOpen_)
export const Smartphone = of(Smartphone_)
export const Printer = of(Printer_)
export const X = of(X_)
export const House = of(House_)
export const FileUp = of(FileUp_)
export const FolderUp = of(FolderUp_)
export const MessageSquareText = of(MessageSquareText_)
export const Copy = of(Copy_)
export const FolderPlus = of(FolderPlus_)
export const FilePlus = of(FilePlus_)
export const ArrowLeft = of(ArrowLeft_)
export const Search = of(Search_)
export const LayoutGrid = of(LayoutGrid_)
export const List = of(List_)
export const Download = of(Download_)
export const Upload = of(Upload_)
export const Send = of(Send_)
export const Pencil = of(Pencil_)
export const Trash2 = of(Trash2_)
export const ChevronRight = of(ChevronRight_)
export const ChevronLeft = of(ChevronLeft_)
export const Lock = of(Lock_)
export const Check = of(Check_)
export const RefreshCw = of(RefreshCw_)
export const RotateCw = of(RotateCw_)
export const FolderInput = of(FolderInput_)
export const Radar = of(Radar_)
export const Pause = of(Pause_)
export const Play = of(Play_)
export const ArrowDown = of(ArrowDown_)
export const ArrowUp = of(ArrowUp_)
export const File = of(File_)
export const FileText = of(FileText_)
export const FilePdf = of(FilePdf_)
export const FileImage = of(FileImage_)
export const FileVideo = of(FileVideo_)
export const FileMusic = of(FileMusic_)
export const FileSpreadsheet = of(FileSpreadsheet_)
export const FileArchive = of(FileArchive_)
export const AppWindow = of(AppWindow_)
export const Presentation = of(Presentation_)
export const HardDrive = of(HardDrive_)
export const Usb = of(Usb_)
export const Person = of(Person_)
export const Folder = of(Folder_)
export const History = of(History_)
export const More = of(More_)
export const Share = of(Share_)
export const People = of(People_)
export const User = of(User_)
export const Pin = of(Pin_)
export const PinOn = of(PinOn_)
export const Pulse = of(Pulse_)
export const Eye = of(Eye_)
export const Clock = of(Clock_)
export const Out = of(Out_)
export const Stop = of(Stop_)
export const Tell = of(Tell_)
