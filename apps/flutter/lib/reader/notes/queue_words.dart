import '../../data/offline/replay.dart';
import '../i18n/language.dart';

String queueNotice(ReaderStrings w, QueueNotice notice) =>
    switch (notice.trouble) {
      QueueTrouble.noteUnsaved => w.notesNotSaved,
      QueueTrouble.noteWaiting => w.notesSavedOffline,
      QueueTrouble.noteChanged => w.appNoteChangedElsewhere,
      QueueTrouble.notesClosed => w.notesKeptClosed,
      QueueTrouble.notesRefused => w.appNotesRefused(
        notice.count,
        notice.count,
      ),
      QueueTrouble.cardsWaiting => w.appReviewsWaitingStorage,
      QueueTrouble.cardChanged => w.appCardChangedElsewhere,
      QueueTrouble.nothingKept => w.appNothingKept,
      QueueTrouble.libraryNeeded => w.waitsForLibrary,
      QueueTrouble.serverRefuses => w.waitsForServer,
    };
