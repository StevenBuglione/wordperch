import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import '../licences.dart';
import 'heading.dart';
import 'phone_rows.dart';

typedef _Terms = List<LicenseParagraph>;

class PhoneLicences extends StatefulWidget {
  const PhoneLicences({super.key});

  @override
  State<PhoneLicences> createState() => _PhoneLicencesState();
}

class _PhoneLicencesState extends State<PhoneLicences> {
  final Future<Map<String, _Terms>> _bundled = _readBundled();
  Map<String, _Terms> _packages = const {};

  @override
  void initState() {
    super.initState();
    unawaited(_read());
  }

  static Future<Map<String, _Terms>> _readBundled() async => {
    await for (final entry in readBundledLicences())
      entry.packages.first: entry.paragraphs.toList(),
  };

  Future<void> _read() async {
    final packages = <String, _Terms>{};
    await for (final entry in LicenseRegistry.licenses) {
      final terms = entry.paragraphs.toList();
      for (final name in entry.packages) {
        if (bundledLicences.containsKey(name)) continue;
        (packages[name] ??= []).addAll(terms);
      }
    }
    final names = packages.keys.toList()
      ..sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase()));
    if (!mounted) return;
    setState(
      () => _packages = {for (final name in names) name: packages[name]!},
    );
  }

  Widget _group(
    Iterable<String> names,
    Future<_Terms> Function(String name) terms,
  ) => PhoneGroup([
    for (final name in names)
      PhoneRow(
        name,
        onTap: () =>
            openPreference<void>(context, PhoneLicence(name, terms(name))),
      ),
  ]);

  @override
  Widget build(BuildContext context) =>
      PhoneSettingsPage(context.words.phoneLicenses, [
        _group(
          bundledLicences.keys,
          (name) async => (await _bundled)[name] ?? const [],
        ),
        if (_packages.isNotEmpty)
          _group(_packages.keys, (name) async => _packages[name]!),
      ]);
}

class PhoneLicence extends StatelessWidget {
  const PhoneLicence(this.name, this.terms, {super.key});
  final String name;
  final Future<List<LicenseParagraph>> terms;

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: terms,
    builder: (context, state) => PhoneSettingsPage(name, [
      for (final part in state.data ?? const <LicenseParagraph>[])
        Padding(
          padding: EdgeInsetsDirectional.only(
            start: 4 + 14.0 * part.indent.clamp(0, 6),
            end: 4,
            bottom: 12,
          ),
          child: text(
            part.text.trim(),
            PhoneType.detail,
            height: 1.4,
            align: part.indent == LicenseParagraph.centeredIndent
                ? TextAlign.center
                : null,
            color: muted,
          ),
        ),
    ]),
  );
}
