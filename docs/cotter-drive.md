# Cotter drive

From Field Studio, select **Cotter drive** or choose **Cotter Bend** in **Drive map**. The regional scene starts at the Field Studio gateway. Select a destination, enter the car and follow Cotter Road. Brake as you approach the parking area. **Park here** stops the vehicle inside the arrival area and unlocks the story.

The route to Cotter Bend is 4.32 km. Cotter Campground is 3.28 km from the gateway. Cotter Bend has day-use parking and a picnic story. The campground is the overnight stop. The Field Studio turnout is an authored entrance into the real route.

## Edit and maintain

The campsite names, parking areas, radii and stories are authored in **data/ewm/journeys.json**. Reload after editing. The route lines and elevation are generated scene data in the Cotter local metre frame. The rendered ground and vehicle wheel contacts use the same height samples and triangle split. The first HTTP scene load includes compact Yellow Box trees and the foldout shelters at the gateway and campground. Additional Yellow Box placements use the same mesh along the route. The Cotter Bend picnic shelter loads as the car approaches the valley.

Run **python tooling/build_journeys_q42.py** after editing the catalogue to rebuild its N3 and Q42 projection.

Each new source asset and Synth package lives in its own repository.

- Eco-intent **cotter-bend-terrain** owns the ground model and elevation grid.
- Eco-intent **cotter-bend-river** owns the water surface.
- Poiesis **cotter-road-corridor** owns the road and parking model.
- Poiesis **cotter-picnic-shelter** owns the gabled shelter.

The website serves hash-addressed distribution copies. It reuses the Yellow Box model from Eco-intent and the Field Studio waymarker from Poiesis.

## Geographic sources

The main road follows ACT Government centrelines. The model uses OpenStreetMap access lanes, parking boundaries and waterways. The Copernicus GLO-30 surface model supplies nominal 30 m elevation data, sampled on a 24 m scene grid. Bridge decks, individual trees and small earthworks are scenic approximations. Use Parks ACT for current visitor information.

- [ACT Government road centrelines](https://services1.arcgis.com/E5n4f1VY84i0xSjy/ArcGIS/rest/services/ACTGOV_ROAD_CENTRELINES/FeatureServer)
- [OpenStreetMap contributors and ODbL](https://www.openstreetmap.org/copyright)
- [Copernicus DEM](https://doi.org/10.5270/esa-c5d3d65)
- [Parks ACT Cotter Bend](https://www.parks.act.gov.au/find-a-nature-park/murrumbidgee-river-corridor/cotter-bend)
- [Parks ACT Cotter Campground](https://www.parks.act.gov.au/find-a-nature-park/murrumbidgee-river-corridor/cotter-campground)
