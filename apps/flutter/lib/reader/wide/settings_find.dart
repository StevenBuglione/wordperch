import 'package:flutter/widgets.dart';

import '../../data/api.dart';
import '../../data/api/calls.g.dart';
import '../../data/server_address.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/settings_find.dart';
import '../../domain/settings_map.dart';
import '../account_advanced.dart';
import '../admin/place.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../navigation.dart';
import '../owner_page.dart' if (dart.library.js_interop) '../owner_web.dart';
import '../settings/phone_data.dart';
import '../settings/phone_settings.dart' show SettingsRowLook;

typedef FoundSetting = ({
  String name,
  String others,
  SettingsRow row,
  PhoneSetting? setting,
  OwnerPlace? place,
  Widget Function()? above,
  ReaderLocation? location,
});

Future<Set<OwnerPlace>> offeredPlaces(Api api) async {
  Future<bool> has(Future<bool> Function() ask) async {
    try {
      return await ask();
    } on Object {
      return false;
    }
  }

  final calls = ApiCalls(api);
  final (music, video, address) = await (
    has(() async {
      await calls.getAdminMusic();
      return true;
    }),
    has(() async => (await calls.getAdminVideo()).sources.isNotEmpty),
    has(() => ServerAddressWatch.offered(api)),
  ).wait;
  return {
    if (music) OwnerPlace.music,
    if (video) OwnerPlace.video,
    if (address) OwnerPlace.address,
  };
}

class SettingsFinder {
  const SettingsFinder(this.session, this.standing, this.offered, this.w);
  final LibrarySession session;
  final ServerStanding standing;
  final Set<OwnerPlace> offered;
  final ReaderStrings w;

  List<FoundSetting> find(String asked) => rankedSettings(
    asked,
    _all(),
    (one) => (name: one.name, others: one.others),
  );

  Iterable<FoundSetting> _all() sync* {
    for (final row in SettingsRow.visible(
      standing,
      asks: session.activity != null,
      helped: session.reader.helpers && !session.offline,
    )) {
      yield _page(row);
      for (final (setting, name) in _settings(row)) {
        yield _setting(row, setting, name);
      }
    }
    if (standing.manages) yield* _places();
  }

  FoundSetting _page(SettingsRow row) => (
    name: row.title(w),
    others: _others(row),
    row: row,
    setting: null,
    place: null,
    above: null,
    location: null,
  );

  String _others(SettingsRow row) => switch (row) {
    SettingsRow.account => w.wideFindAccount,
    SettingsRow.inbox => w.wideFindInbox,
    SettingsRow.activity => w.wideFindActivity,
    SettingsRow.aiActivity => w.wideFindAiActivity,
    SettingsRow.helpers => w.wideFindHelpers,
    SettingsRow.theme => w.wideFindTheme,
    SettingsRow.intelligence => w.wideFindAi,
    SettingsRow.devices => w.wideFindDevices,
    SettingsRow.notifications => w.wideFindNotifications,
    SettingsRow.library => w.wideFindLibrary,
    SettingsRow.server || SettingsRow.claim => w.wideFindServer,
    SettingsRow.help => w.wideFindHelp,
  };

  FoundSetting _setting(SettingsRow row, PhoneSetting setting, String name) {
    final (Widget Function()? above, String? path) = switch (setting) {
      PhoneSetting.exportAndImport ||
      PhoneSetting.forgetBook ||
      PhoneSetting.keepAskHistory ||
      PhoneSetting.deleteProfile => (() => PhoneDataPage(session), 'data'),
      PhoneSetting.automations ||
      PhoneSetting.scripts => (() => AccountAdvanced(session), null),
      _ => (null, null),
    };
    return (
      name: name,
      others: '',
      row: row,
      setting: setting,
      place: null,
      above: above,
      location: path == null ? null : ReaderLocation(['settings', path], name),
    );
  }

  Iterable<(PhoneSetting, String)> _settings(SettingsRow row) {
    final online = !session.offline, asks = online && session.reader.canAsk;
    final account = online && session.reader.wordPerchAccount;
    return switch (row) {
      SettingsRow.account => [
        if (account) (PhoneSetting.password, w.settingsPassword),
        if (account && WordPerchAccounts(session.api).passkeys)
          (PhoneSetting.passkeys, w.phonePasskeys),
        if (online && session.reader.finishAccount)
          (PhoneSetting.addSignIn, w.finishAccountTitle),
        if (online) ...[
          (PhoneSetting.signOut, w.settingsSignOut),
          if (account)
            (PhoneSetting.signOutEverywhere, w.phoneSignOutEverywhere),
          (PhoneSetting.exportAndImport, w.settingsExportData),
          (PhoneSetting.exportAndImport, w.settingsImportExport),
          (PhoneSetting.forgetBook, w.settingsForgetBook),
          if (asks) (PhoneSetting.keepAskHistory, w.settingsKeepAskHistory),
          (PhoneSetting.deleteProfile, w.settingsDeleteProfile),
          (PhoneSetting.automations, w.settingsAutomations),
          (PhoneSetting.scripts, w.settingsYourScripts),
        ],
      ],
      SettingsRow.theme => [
        (PhoneSetting.appTheme, w.settingsAppTheme),
        (PhoneSetting.textSize, w.settingsTextSize),
        (PhoneSetting.font, w.phoneFont),
        (PhoneSetting.ownFonts, w.settingsYourFonts),
        (PhoneSetting.language, w.languageTitle),
        (PhoneSetting.reduceTransparency, w.settingsReduceTransparency),
      ],
      SettingsRow.intelligence when asks => [
        (PhoneSetting.aiAccounts, w.phoneAiAccounts),
        (PhoneSetting.model, w.settingsModel),
        (PhoneSetting.keepNotes, w.phoneKeepNotes),
        (PhoneSetting.askAboutChapters, w.phoneAskAboutChapters),
        if (session.adding?.looksUp ?? false)
          (PhoneSetting.lookForBooks, w.phoneLookForBooks),
        (PhoneSetting.voiceAgent, w.talkVoice),
        (PhoneSetting.aiReadingLog, w.clientWhatAIHasRead),
        (PhoneSetting.aiApps, w.phoneAiApps),
      ],
      SettingsRow.notifications when online => [
        (PhoneSetting.newBooks, w.clientUpdateBooks),
        (PhoneSetting.xrayGuides, w.clientUpdateXray),
        (PhoneSetting.adminReplies, w.clientAdminReplies),
        if (session.reader.helpers)
          (PhoneSetting.helperMessages, w.helpersAlerts),
        (PhoneSetting.readingReminder, w.phoneReminder),
      ],
      SettingsRow.library => [
        (PhoneSetting.serverAddress, w.settingsServer),
        if (online) (PhoneSetting.libraries, w.settingsYourLibraries),
        if (session.downloads != null)
          (PhoneSetting.savedBooks, w.settingsSavedBooks),
        if (online) ...[
          (PhoneSetting.missingVolumes, w.settingsHideMissingVolumes),
          (PhoneSetting.readingApps, w.phoneReadingApps),
        ],
      ],
      SettingsRow.help => [
        (PhoneSetting.contactAdmin, w.phoneContactAdmin),
        (PhoneSetting.version, w.settingsVersion),
        (PhoneSetting.licenses, w.phoneLicenses),
      ],
      _ => const [],
    };
  }

  Iterable<FoundSetting> _places() => [
    for (final place in const [
      ...OwnerPlace.server,
      ...OwnerPlace.inPeople,
      ...OwnerPlace.inAdvanced,
    ])
      if (_exists(place))
        (
          name: place.title(w),
          others: _placeOthers(place),
          row: SettingsRow.server,
          setting: null,
          place: place,
          above: () =>
              OwnerPage(session.access, reader: true, initial: place.path),
          location: place.location(w),
        ),
  ];

  bool _exists(OwnerPlace place) => switch (place) {
    OwnerPlace.music ||
    OwnerPlace.video ||
    OwnerPlace.address => offered.contains(place),
    OwnerPlace.customPlugins => session.api.powers.develop,
    _ => true,
  };

  String _placeOthers(OwnerPlace place) => switch (place) {
    OwnerPlace.readers => w.wideFindPeople,
    OwnerPlace.libraries => w.wideFindLibraries,
    OwnerPlace.backups => w.wideFindBackups,
    OwnerPlace.updates => w.wideFindUpdates,
    OwnerPlace.problems => w.wideFindProblems,
    OwnerPlace.address => w.wideFindAddress,
    OwnerPlace.specialDays => w.wideFindDays,
    _ => '',
  };
}
