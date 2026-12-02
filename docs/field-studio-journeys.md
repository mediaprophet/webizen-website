# Field Studio drives

Open **Drive map** in the QualiaPortal world, pick a map and select a place. Follow the road with WASD or the arrow keys. At the destination, select **Park here** to brake and exit drive mode, then open the story. Mobile pedals use the same vehicle controller.

## Edit the map and stories

Edit **data/ewm/journeys.json** and reload. It owns the maps, campsites, parking positions and stories. Local parking uses the world's [x, z] coordinates in metres. The radius sets how close the driver needs to get. Waypoints follow the modelled terrain. Public reference sites use [longitude, latitude] in WGS84 and open their stories from the regional map.

Run **python tooling/build_journeys_q42.py** from the website repository after an authoring change. It regenerates the N3, Q42 and digest receipt. The game demo consumes a generated snapshot. Refresh its JSON and Q42 when updating both projects.

## Asset ownership

Maintain each species in its Eco-intent asset repository. The new waymarker has its own folder at **C:/github/poiesis/camp-route-marker**. The story fetches its preview when opened and the compact model when the visitor follows its download link. Existing world scenery continues to use the QualiaPortal streaming path.

## Regional geometry and statistical layers

The Western Canberra map displays ACT Government road centrelines for future modelling and routing. The local maps display the playable world corridor. **tooling/fetch_journey_roads.py** records the road source and licence with the geometry.

Admit source RDF into Q42 and query by geography edition, level and area code. Project area geometries into a same-origin GeoJSON FeatureCollection with stable feature IDs, WGS84 Polygon or MultiPolygon geometry, numeric values, units, observation period and source. The atlas fetches a configured layer when a visitor enables it. Add new layer definitions to the existing journey file.

Example entry for the overlays array

    {"id":"population","title":"Population","map":"act","url":"/data/ewm/maps/population.geojson","valueField":"population","breaks":[100,1000],"colors":["#aec5ad","#528b73","#215848"]}

## Synth and runtime assignments

The accompanying inventory lists 400 registered operations across 58 categories in Synth 0.0.41.19. Use geospatial vector transcode and geodesy baking for maps and terrain. Bind input and vehicle contact to the existing world host. The waymarker uses manifold revolve and compile_10d_pbr. Species modelling stays in Eco-intent with the foliage, vegetation and species contracts and each taxon's evidence bundle. For the Deep Space story, ephemeris propagation covers time and orbits, planetary limb rendering covers sky views, and the deep-space RF link covers signal delay.

The playable view uses the existing WebGPU and WebGL2 entry points. Native verification covered the Synth waymarker preview.
