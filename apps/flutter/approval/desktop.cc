#include "my_application.h"

// Keep the generated Flutter runner and apply the Kotlin host's window bounds.
static void size_review(GtkApplication* app, gpointer) {
  GtkWindow* window = gtk_application_get_active_window(app);
  if (!window) return;
  gtk_window_set_title(window, "WordPerch Personal");
  GtkWidget* bar = gtk_window_get_titlebar(window);
  if (GTK_IS_HEADER_BAR(bar))
    gtk_header_bar_set_title(GTK_HEADER_BAR(bar), "WordPerch Personal");
  gtk_window_set_default_size(window, 512, 560);
  gtk_widget_set_size_request(GTK_WIDGET(window), 370, 380);
  gtk_window_set_position(window, GTK_WIN_POS_CENTER);
}

int main(int argc, char** argv) {
  if (argc != 1) return 1;
  g_autoptr(MyApplication) app = my_application_new();
  g_signal_connect_after(app, "activate", G_CALLBACK(size_review), nullptr);
  return g_application_run(G_APPLICATION(app), argc, argv);
}
