# Saecula per Windows x64

Estrai tutto lo ZIP in una cartella scrivibile e avvia `Saecula.exe`. Il catalogo funziona localmente e il pacchetto contiene il motore e il renderer.

1. Inserisci un nome e un seed, poi scegli **Crea mondo**.
2. Usa la mappa, il censimento e le comunità per osservare il mondo. Seleziona un individuo per vedere la sua cronologia e, quando è vivo e attivo, i suoi bisogni, ricordi e rapporti attuali.
3. Usa **Pausa** per fermare l’avanzamento senza chiudere la sessione. **Sospendi mondo** salva il checkpoint e libera il writer. **Arresta motore** salva e chiude il processo. Chiudendo soltanto la finestra, un mondo attivo continua ad avanzare.
4. Dal catalogo, **Apri** consulta il mondo, **Riprendi** riavvia un mondo sospeso con un motore compatibile e **Concludi** chiude definitivamente il mondo dopo una conferma. Puoi riaprire i mondi conclusi per leggerne la cronologia.

Saecula conserva i mondi in `%APPDATA%\Saecula\world-catalog` e le copie dei motori compatibili in `%APPDATA%\Saecula\archive-engines`. Conserva entrambe le cartelle nei backup. Sospendi o arresta i mondi prima di copiarli.

Usa **Apri archivio esistente** per aggiungere al catalogo una cartella di archivio scelta dal selettore di Windows. Saecula conserva un riferimento alla cartella originale.

Un mondo creato con un motore precedente rimane consultabile. Prima di creare mondi con un motore incompatibile, concludi quelli precedenti dal catalogo. Se Saecula chiede il motore originale, conserva l’archivio e ripristina la build compatibile. Le build portatili leggono i dati dal profilo Windows anche dopo lo spostamento della cartella estratta.
