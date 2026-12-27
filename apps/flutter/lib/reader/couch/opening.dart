import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_models.dart';
import '../../domain/lent_ai.dart';
import '../../kit.dart';
import '../../speech/dictation.dart';
import '../artwork.dart';
import '../ask_controller.dart';
import '../chat/message.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'ai_off.dart';
import 'ask_bar.dart';
import 'panes.dart';
import 'phone_input.dart';
import 'rows.dart';

extension AskingFromTheCouch on AskController {
  bool mayAsk(LentAi lent) =>
      lent.any && (lent.byUse || !(selected?.costs ?? false));

  bool get canAsk {
    if (models == null) return true;
    final Model? model = selected;
    return model != null && model.enabled;
  }
}

class CouchOpening extends StatelessWidget {
  const CouchOpening(
    this.session,
    this.chat, {
    required this.ask,
    required this.first,
    this.waiting = false,
    this.speech,
    this.asking,
    this.phone = PhoneHelp.away,
    super.key,
  });
  final LibrarySession session;
  final AskController chat;
  final ValueChanged<String> ask;
  final FocusNode first;
  final bool waiting;
  final Dictation? speech;
  final GlobalKey<CouchAskState>? asking;
  final PhoneHelp phone;

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: session.home,
    builder: (context, home) {
      final words = context.words;
      final CatalogBook? book = chat.book ?? home.data?.askBook;
      void about(String question) {
        if (book != null && chat.book == null) chat.selectBook(book);
        ask(question);
      }

      return SingleChildScrollView(
        padding: EdgeInsets.only(
          top: CouchScroll.lead,
          bottom: CouchScroll.foot(context),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: ReadStep.inset),
              child: Row(
                spacing: 40,
                children: [
                  if (book != null) BookCover(session, book, 260, lifted: true),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 12,
                      children: [
                        text(
                          words.couchWhatToAsk,
                          CouchText.head,
                          bold: true,
                          tracking: -.6,
                          lines: 2,
                        ),
                        if (book != null)
                          text(
                            words.couchAbout(book.title),
                            CouchText.body,
                            color: muted,
                            lines: 2,
                          ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
            gap(36),
            Padding(
              padding: EdgeInsets.symmetric(
                horizontal: waiting ? ReadStep.inset : 0,
              ),
              child: waiting
                  ? StepsLine(words.couchThinking)
                  : !chat.canAsk
                  ? ReadStep(
                      text(
                        words.clientConnectAnAIAccountOnYourPhone,
                        CouchText.body,
                        height: 1.4,
                      ),
                      focusNode: first,
                    )
                  : !chat.mayAsk(session.lentAi)
                  ? CouchAiOff(byUse: session.lentAi.any, focusNode: first)
                  : CouchAsk(
                      about,
                      ideas: book == null
                          ? [words.couchIdeaNext]
                          : [
                              words.couchIdeaRecap,
                              words.couchIdeaPeople,
                              words.couchIdeaOpen,
                            ],
                      first: first,
                      speech: speech,
                      phone: phone,
                      key: asking,
                    ),
            ),
          ],
        ),
      );
    },
  );
}
