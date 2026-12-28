import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/reader_account.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../device_style.dart';
import '../settings/phone_choice.dart';
import 'language.dart';

class LanguagePicker extends StatelessWidget {
  const LanguagePicker(this.account, {super.key});
  final ReaderAccount account;

  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context);
    if (style == null) return const SizedBox.shrink();
    final current = style.language;
    final words = context.words;
    final choices = {
      deviceLanguage: words.languageDevice,
      'en': 'English',
      'es': 'Español',
      if (kDebugMode) 'en-XA': 'Ëñĝļîšĥ (pseudo)',
    };
    if (displayOf(context).mobile) {
      return PhoneChoice(
        words.languageTitle,
        choices,
        current,
        (value) => unawaited(style.chooseLanguage(account, value)),
        help: words.languageNote,
        fallback: words.languageDevice,
      );
    }
    return ListTile(
      leading: const WpGlyph(Icons.language),
      title: Text(words.languageTitle),
      subtitle: Text(choices[current] ?? words.languageDevice),
      trailing: const WpGlyph(Icons.chevron_right),
      onTap: () async {
        final selection = await showPanel<String>(
          context,
          Builder(
            builder: (ctx) => Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: [
                Semantics(
                  header: true,
                  child: Text(
                    ctx.words.languageTitle,
                    style: Theme.of(ctx).textTheme.titleLarge,
                  ),
                ),
                const SizedBox(height: 8),
                Text(ctx.words.languageNote),
                const SizedBox(height: 12),
                for (final item in choices.entries)
                  ListTile(
                    autofocus: current == item.key,
                    selected: current == item.key,
                    title: Text(item.value),
                    trailing: current == item.key
                        ? const WpGlyph(Icons.check)
                        : null,
                    onTap: () => Navigator.pop(ctx, item.key),
                  ),
              ],
            ),
          ),
        );
        if (selection == null || selection == current || !context.mounted) {
          return;
        }
        unawaited(style.chooseLanguage(account, selection));
      },
    );
  }
}
