import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

const bundledLicences = {
  'Inter': 'assets/Inter-OFL.txt',
  'JetBrains Mono': 'assets/JetBrainsMono-OFL.txt',
  'LobeHub icons': 'assets/LOBE-ICONS-LICENSE.txt',
  'Lucide icons': 'assets/LUCIDE-LICENSE.txt',
  'Material Icons': 'assets/MaterialIcons-LICENSE.txt',
  'Newsreader': 'assets/Newsreader-OFL.txt',
  if (kIsWeb) ...{
    'Noto': 'assets/Noto-OFL.txt',
    'Roboto': 'assets/Roboto-LICENSE.txt',
  },
};
bool _listed = false;

Stream<LicenseEntry> readBundledLicences() async* {
  for (final MapEntry(key: name, value: path) in bundledLicences.entries) {
    yield LicenseEntryWithLineBreaks([name], await rootBundle.loadString(path));
  }
}

void showLicences(BuildContext context) {
  if (!_listed) LicenseRegistry.addLicense(readBundledLicences);
  _listed = true;
  showLicensePage(context: context, applicationName: 'WordPerch');
}
