class ServerStanding {
  const ServerStanding({
    this.open = false,
    this.linked = false,
    this.unclaimed = false,
    this.appointed = false,
  });
  final bool open, linked, unclaimed, appointed;

  bool get manages => open || linked;
  bool get finishes => appointed && !linked;
  bool get invited => !manages && unclaimed && !finishes;
  bool get asksInHelp => !manages && !unclaimed;
}

enum SettingsRow {
  account,
  inbox,
  activity,
  aiActivity,
  helpers,
  theme,
  intelligence,
  devices,
  notifications,
  library,
  server,
  claim,
  help;

  bool get administers => this == server || this == claim;

  bool shownTo(
    ServerStanding standing, {
    bool asks = true,
    bool helped = false,
  }) => switch (this) {
    server => standing.manages,
    claim => standing.invited,
    aiActivity => asks,
    helpers => helped,
    _ => true,
  };

  static List<SettingsRow> visible(
    ServerStanding standing, {
    bool asks = true,
    bool helped = false,
  }) => [
    for (final row in values)
      if (row.shownTo(standing, asks: asks, helped: helped)) row,
  ];
}

enum PhoneSetting {
  profile(SettingsRow.account),
  providerSignIn(SettingsRow.account),
  password(SettingsRow.account),
  passkeys(SettingsRow.account),
  addSignIn(SettingsRow.account),
  appLock(SettingsRow.account),
  exportAndImport(SettingsRow.account),
  forgetBook(SettingsRow.account),
  keepAskHistory(SettingsRow.account),
  clearAskHistory(SettingsRow.account),
  deleteProfile(SettingsRow.account),
  automations(SettingsRow.account),
  scripts(SettingsRow.account),
  signOut(SettingsRow.account),
  signOutEverywhere(SettingsRow.account),

  appTheme(SettingsRow.theme),
  textSize(SettingsRow.theme),
  font(SettingsRow.theme),
  ownFonts(SettingsRow.theme),
  language(SettingsRow.theme),
  reduceTransparency(SettingsRow.theme),
  screenReaderDetail(SettingsRow.theme),
  boldText(SettingsRow.theme, kept: true),
  focusRing(SettingsRow.theme, kept: true),
  reduceMotion(SettingsRow.theme, kept: true),
  followVoice(SettingsRow.theme, kept: true),
  usualLayout(SettingsRow.theme, kept: true),

  aiAccounts(SettingsRow.intelligence),
  model(SettingsRow.intelligence),
  oneModel(SettingsRow.intelligence, kept: true),
  keepNotes(SettingsRow.intelligence),
  askAboutChapters(SettingsRow.intelligence),
  lookForBooks(SettingsRow.intelligence),
  voiceAgent(SettingsRow.intelligence),
  speechInput(SettingsRow.intelligence, kept: true),
  aiReadingLog(SettingsRow.intelligence),
  aiApps(SettingsRow.intelligence),

  newBooks(SettingsRow.notifications),
  xrayGuides(SettingsRow.notifications),
  adminReplies(SettingsRow.notifications),
  helperMessages(SettingsRow.notifications),
  readingReminder(SettingsRow.notifications),
  deviceAlerts(SettingsRow.notifications),
  quietHours(SettingsRow.notifications, kept: true),

  serverAddress(SettingsRow.library),
  libraries(SettingsRow.library),
  kavitaAccount(SettingsRow.library),
  missingVolumes(SettingsRow.library),
  savedBooks(SettingsRow.library),
  readingApps(SettingsRow.library),
  plugins(SettingsRow.library),
  pluginSettings(SettingsRow.library),

  contactAdmin(SettingsRow.help),
  version(SettingsRow.help),
  development(SettingsRow.help),
  licenses(SettingsRow.help);

  const PhoneSetting(this.row, {this.kept = false});
  final SettingsRow row;
  final bool kept;
}

const settingsLinks = <String, SettingsRow>{
  'account': SettingsRow.account,
  'data': SettingsRow.account,
  'privacy': SettingsRow.account,
  'notes': SettingsRow.account,
  'inbox': SettingsRow.inbox,
  'activity': SettingsRow.activity,
  'aiActivity': SettingsRow.aiActivity,
  'helpers': SettingsRow.helpers,
  'theme': SettingsRow.theme,
  'reading': SettingsRow.theme,
  'personalize': SettingsRow.theme,
  'accessibility': SettingsRow.theme,
  'home': SettingsRow.theme,
  'intelligence': SettingsRow.intelligence,
  'voice': SettingsRow.intelligence,
  'xray': SettingsRow.intelligence,
  'devices': SettingsRow.devices,
  'notifications': SettingsRow.notifications,
  'library': SettingsRow.library,
  'connections': SettingsRow.library,
  'server': SettingsRow.server,
  'admin': SettingsRow.server,
  'claim': SettingsRow.claim,
  'help': SettingsRow.help,
  'about': SettingsRow.help,
};

const dataLinks = {'data', 'privacy', 'notes'};

const usualQuietHours = '22-7';

bool alerts(String? route, {bool phone = true}) =>
    route == 'every' || phone && route == 'phone';
String alertRoute({required bool on}) => on ? 'every' : 'inbox';
bool reminds(String? time) => time != null && time != 'off';
String reminderTime({required bool on}) => on ? '20:00' : 'off';
bool keptQuietHours(String? hours) =>
    hours != null && hours != 'off' && hours != usualQuietHours;
