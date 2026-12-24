import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

const _fonts = {
  'Inter': 'assets/Inter-OFL.txt',
  'JetBrains Mono': 'assets/JetBrainsMono-OFL.txt',
  'Newsreader': 'assets/Newsreader-OFL.txt',
};
bool _listed = false;

Stream<LicenseEntry> fontLicences() async* {
  for (final MapEntry(key: name, value: path) in _fonts.entries) {
    yield LicenseEntryWithLineBreaks([name], await rootBundle.loadString(path));
  }
}

void showLicences(BuildContext context) {
  if (!_listed) LicenseRegistry.addLicense(fontLicences);
  _listed = true;
  showLicensePage(context: context, applicationName: 'WordPerch');
}
