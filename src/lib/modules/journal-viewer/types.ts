export type JournalTab = 'journal' | 'auth' | 'audit' | 'threats';

export interface LogItem {
  PRIORITY: string | number;
  __REALTIME_TIMESTAMP: string;
  _SYSTEMD_UNIT?: string;
  SYSLOG_IDENTIFIER?: string;
  MESSAGE: string;
  count?: number;
  _unique_id?: string;
  /** lower-cased searchable text, built once per fetch instead of per keystroke */
  _hay?: string;
  [key: string]: any;
}

export interface StructuredLogField {
  key: string;
  label: string;
  val: any;
  desc: string;
}
