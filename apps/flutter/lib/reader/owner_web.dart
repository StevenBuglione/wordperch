import 'package:flutter/material.dart';
import '../data/access.dart';
import 'components.dart';
import 'owner_page.dart' deferred as admin;

/// Administration is outside the sign-in and reading path. Authorisation
/// remains the responsibility of the session and the real owner page.
class OwnerPage extends StatefulWidget {
  const OwnerPage(this.access, {super.key, this.reader = false, this.initial});
  final Access access;
  final bool reader;
  final String? initial;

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
      initial: widget.initial,
    ),
    retry: () => setState(() => load = admin.loadLibrary()),
  );
}
