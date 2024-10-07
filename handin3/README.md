# Hand in 3

## Website
The website now uses our own API hosted on DigitalOcean to fetch the data.

The website is deployed using docker compose, and can now be accessed at http://138.68.126.133/

## API
For our API, we are using a simple DigitalOcean droplet hosted at 138.68.126.133 

We are using docker and docker compose to deploy the instance. The container is published to docker hub for easier deployment.

Secrets are managed using a .env file of the following format:
```
BROKER_URL=...
BROKER_PORT=..
MQTT_USER=...
MQTT_PASS=...
```

And the API can be deployed simply with `docker compose up`.

The documentation is located `138.68.126.133/openapi`.

## UI Flow
The UI Flow program is similar to last hand in, except now the data is published to the MQTT broker given to us for the course. 

The data is pushed to the topics 'NurseRedheart/co2' and 'NurseRedheart/tvoc'. 

To use the program, insert the right credentials when initiating the MQTT client.

