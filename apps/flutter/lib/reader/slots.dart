import 'package:material_ui/material_ui.dart';

import 'intelligence/accounts.dart';
import 'library_session.dart';
import 'pairing.dart';

Widget devicesPage(LibrarySession session, {String? code}) =>
    DevicesPage(session, initialCode: code);

Widget aiAccountsPage(LibrarySession session) => IntelligenceAccounts(session);

WidgetBuilder? appLockPage(LibrarySession session) => null;
