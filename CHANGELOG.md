# Changelog

Toutes les évolutions notables de Skript Drive. Ce fichier est embarqué dans l'application
(fenêtre « Nouveautés ») : gardez le format `## [version] — date`, puis `### Nouveautés`,
`### Améliorations` ou `### Corrections`.

## [0.2.0] — 2026-12-19
**Nouveau design, paramètres complets et animations fluides**

### Nouveautés
- Fenêtre Paramètres (Ctrl+,) : apparence, animations, performance, fichiers, éditeur et à-propos, avec enregistrement automatique
- Thèmes prédéfinis (Océan, Clair classique, Abysses AMOLED, Nord, Sépia, Forêt, Minuit) et couleur d'accent personnalisable, dérivée de l'icône Skript Drive
- Fonds d'écran : uni, aurore, maillage, points ou grille, avec option d'animation lente
- Niveau de verre (transparence des panneaux), arrondi des coins, densité d'affichage, taille de police, échelle de l'interface, police système ou intégrée
- Dégradés de couleur en mouvement au survol des boutons, onglets, lignes de fichiers et éléments de menu
- Animations de glissement et de fondu à l'ouverture et à la fermeture des menus, boîtes de dialogue, onglets, barre latérale et éditeur rapide
- Fenêtre « Nouveautés » (ce changelog), ouverte automatiquement après une mise à jour
- Performance : modes Qualité / Équilibré / Performance, synchronisation verticale, anticrénelage, nombre de threads, intervalle d'actualisation des disques
- Colonnes de la liste configurables (date, type, taille), format de date, icônes, confirmation de suppression
- Éditeur rapide : limites de taille (texte, image, aperçu hexadécimal), délai de debounce et numéros de ligne réglables

### Améliorations
- Interface entièrement redessinée : panneaux flottants vitrés et arrondis, barre d'outils avec logo, onglets en pilules animées, barre d'état
- Palette de couleurs issue du logo (marine, bleu, cyan) à la place du thème sombre par défaut d'egui
- Le bouton « Fichiers cachés », la barre latérale et les colonnes mémorisent maintenant leur état entre deux lancements
- Chargement de l'icône de fenêtre et du logo de la barre d'outils à partir de la même ressource

### Corrections
- Compilation : appel ambigu à `by_ref()` dans l'éditeur rapide (traits `Read` et `Write` simultanément en portée)

## [0.1.0] — Version initiale
**Explorateur de fichiers ultra-rapide, 100 % Rust**

### Nouveautés
- Lecture de dossiers asynchrone (FindFirstFileExW) et liste virtualisée, fluide jusqu'à plus de 100 000 éléments
- Double panneau, onglets, historique, fil d'Ariane, filtre et tri naturel
- Menu contextuel hybride avec accès au menu Windows
- Éditeur et visualisateur rapide : texte, images et aperçu hexadécimal, sauvegarde atomique
- Favoris, accès rapide et liste des disques avec espace libre
- Copie, déplacement, suppression, renommage et glisser-déposer en arrière-plan
