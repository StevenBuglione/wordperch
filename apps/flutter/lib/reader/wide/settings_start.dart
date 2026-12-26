import '../../data/location.dart';
import '../../domain/ai_account.dart';
import '../../domain/settings_map.dart';
import '../intelligence/accounts.dart';
import '../library_session.dart';
import '../owner_page.dart' if (dart.library.js_interop) '../owner_web.dart';
import '../settings/phone_data.dart';
import '../shelves.dart';
import '../slots.dart';
import '../typefaces.dart';
import 'settings.dart';

SettingsStart? settingsStart(
  LibrarySession session,
  BookAction open,
  ReaderLocation route, {
  String? scan,
  SignInLink? handoff,
}) {
  final id = route.id;
  final asks = session.reader.canAsk;
  SettingsStart at(SettingsRow row) =>
      (row: row, page: null, above: null, place: null);
  switch (route.key) {
    case 'inbox':
      return at(SettingsRow.inbox);
    case 'admin' when session.access.holdsOwner:
      if (id == null) return at(SettingsRow.server);
      return (
        row: SettingsRow.server,
        page: null,
        above: OwnerPage(session.access, reader: true, initial: id),
        place: route,
      );
    case 'settings' when id == 'openrouter' && asks:
      return null;
    case 'settings' when id == 'intelligence' && handoff != null && asks:
      return (
        row: SettingsRow.intelligence,
        page: null,
        above: IntelligenceAccounts(session, link: handoff),
        place: route,
      );
    case 'settings' when id == 'fonts':
      return (
        row: SettingsRow.theme,
        page: null,
        above: Typefaces(session.fonts),
        place: route,
      );
    case 'settings' when id == 'devices':
      return (
        row: SettingsRow.devices,
        page: devicesPage(session, code: scan),
        above: null,
        place: null,
      );
    case 'settings' when dataLinks.contains(id):
      return (
        row: SettingsRow.account,
        page: null,
        above: PhoneDataPage(session),
        place: route,
      );
    case 'settings':
      return at(settingsLinks[id] ?? SettingsRow.account);
  }
  return null;
}
