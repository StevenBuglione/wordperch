import 'package:material_ui/material_ui.dart';

import '../../data/access.dart';
import '../../data/catalog.dart';
import '../intelligence/accounts.dart';
import '../library_session.dart';
import '../settings/heading.dart';

Future<void> connectAi(
  BuildContext context,
  Access access,
  ReaderIdentity reader,
) async {
  final session = LibrarySession(access, reader);
  try {
    await openPreference<void>(context, IntelligenceAccounts(session));
  } finally {
    session.dispose();
  }
}
