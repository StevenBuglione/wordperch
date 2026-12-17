import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/highlight_routes.dart';
import '../../data/computer_links.dart';
import '../../data/study.dart';
import '../../domain/highlight_target.dart';
import '../components.dart';
import '../../kit.dart';

class HighlightActions extends StatefulWidget {
  const HighlightActions(
    this.study,
    this.data,
    this.quote,
    this.choose,
    this.personal,
    this.setup, {
    super.key,
  });
  final Study study;
  final Json data;
  final String quote;
  final ValueChanged<List<Choice>> choose;
  final ValueChanged<PersonalModel> personal;
  final VoidCallback? setup;
  @override
  State<HighlightActions> createState() => _HighlightActionsState();
}

class _HighlightActionsState extends State<HighlightActions> {
  late final choices = highlightRoutes(widget.study, widget.data, widget.quote);
  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: choices,
    builder: (context, snapshot) {
      final routes = snapshot.data;
      if (routes == null ||
          displayOf(context).couch ||
          widget.study.api.isDisplay) {
        return const SizedBox.shrink();
      }
      final options = routes.choices;
      if (options.isNotEmpty) {
        final target = HighlightTarget.of(options.first.id)!;
        final label = switch (target) {
          HighlightTarget.practice => 'My computer',
          HighlightTarget.sample => 'Practice models',
          _ => 'ChatGPT',
        };
        return action(
          label,
          target.live ? Icons.hub_outlined : Icons.menu_book_outlined,
          () => widget.choose(options),
          flat: true,
        );
      }
      if (widget.setup == null) return const SizedBox.shrink();
      if (routes.setup) {
        return action(
          context.words.optionsSetUpChatgpt,
          Icons.settings_outlined,
          widget.setup!,
          flat: true,
        );
      }
      return Wrap(
        spacing: 12,
        children: [
          for (final model in routes.accounts)
            action(
              routes.accounts.length == 1
                  ? context.words.optionsExplainChatgpt
                  : 'ChatGPT · Account ${model.slot + 1}',
              Icons.hub_outlined,
              () => widget.personal(model),
              flat: true,
            ),
        ],
      );
    },
  );
}
