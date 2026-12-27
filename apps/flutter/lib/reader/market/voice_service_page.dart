import 'package:material_ui/material_ui.dart';

import '../admin/common.dart';
import '../admin/phone_style.dart';
import '../admin/voice_service.dart';
import '../i18n/language.dart';
import 'live.dart';

class VoiceServicePage extends StatelessWidget {
  const VoiceServicePage(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) {
    final page = MarketPage(context.words.adminVoiceTitle, [
      VoiceServicePanel(api, titled: false),
    ]);
    return displayOf(context).mobile ? PhoneOwnerStyle(child: page) : page;
  }
}
