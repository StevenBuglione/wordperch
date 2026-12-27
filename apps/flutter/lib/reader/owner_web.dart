import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import 'admin/place.dart';
import 'components.dart';
import 'owner_page.dart' deferred as admin;
import 'settings/pane.dart';

class OwnerPage extends StatefulWidget implements BroadSettings {
  const OwnerPage(
    this.access, {
    super.key,
    this.reader = false,
    this.runsServer = false,
    this.initial,
  });
  final Access access;
  final bool reader, runsServer;
  final String? initial;

  @override
  bool get broad => broadPlace(initial);

  @override
  State<OwnerPage> createState() => _OwnerPageState();
}

class _OwnerPageState extends State<OwnerPage> {
  late Future<void> load = admin.loadLibrary();

  @override
  Widget build(BuildContext context) => Pending<void>(
    load,
    (_) => admin.OwnerPage(
      widget.access,
      reader: widget.reader,
      runsServer: widget.runsServer,
      initial: widget.initial,
    ),
    retry: () => setState(() {
      load = admin.loadLibrary();
    }),
  );
}
