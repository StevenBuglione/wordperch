import 'package:material_ui/material_ui.dart';

import 'devices/phone_devices.dart';
import 'intelligence/accounts.dart';
import 'intelligence/phone_activity.dart';
import 'library_session.dart';

Widget devicesPage(LibrarySession session, {String? code}) =>
    PhoneDevices(session, initialCode: code);

Widget aiAccountsPage(LibrarySession session) => IntelligenceAccounts(session);

Widget aiActivityPage(LibrarySession session) => PhoneActivityPage(session);
