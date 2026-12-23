import 'package:material_ui/material_ui.dart';

import '../../data/marketplace.dart';
import '../admin/common.dart';
import '../admin/phone_style.dart';
import '../admin/plugins.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'live.dart';

class CustomPluginsPage extends StatelessWidget {
  const CustomPluginsPage(
    this.api, {
    this.powers = const PluginPowers(),
    super.key,
  });
  final Api api;
  final PluginPowers powers;

  @override
  Widget build(BuildContext context) {
    final page = MarketPage(context.words.marketCustom, [
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 18),
        child: text(
          context.words.marketCustomNever,
          PhoneType.note,
          color: muted,
        ),
      ),
      OwnerPlugins(api, powers: powers),
    ]);
    return displayOf(context).mobile ? PhoneOwnerStyle(child: page) : page;
  }
}
